//! Installs ReviveOS over the internet.

use crate::bios;
use crate::boot::Boot;
use crate::catalog;
use crate::disks::{self, TARGET, fat_id};
use crate::init::btrfs_id;
use crate::store::{self, Store, write_atomic};
use crate::sys::{self, Mounted};
use crate::ui::{self, size};
use crate::version::{App, System, Version, now};
use crate::window::{self, Button, Field, Group, Pick};
use crate::{activate, net, packed, pkg, say};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, chown, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const CATALOG: &str = "/revive/catalog.zst";
const ZONES: &str = "/share/zoneinfo";
const BOOT_SIZE: u64 = 1 << 30;
const SMALLEST: u64 = 12 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// Erase the whole disk.
    Whole,
    /// Use only the free space and leave every existing partition alone.
    Free,
    /// Put ReviveOS where this partition is and leave the others alone.
    Part(u32),
}

/// Everything the installer needs to know. Can also come from a file.
#[derive(Debug, Serialize, Deserialize)]
pub struct Answers {
    pub disk: String,
    pub space: Space,
    pub hostname: String,
    pub user: String,
    pub password: String,
    #[serde(default = "utc")]
    pub timezone: String,
    #[serde(default)]
    pub keymap: String,
    #[serde(default)]
    pub server: String,
    /// More packages to install, by name.
    #[serde(default)]
    pub extras: Vec<String>,
}

fn utc() -> String {
    "UTC".into()
}

fn good_name(n: &str, max: usize) -> bool {
    n.len() <= max
        && n.starts_with(|c: char| c.is_ascii_lowercase())
        && !n.ends_with('-')
        && n.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

impl Answers {
    fn check(&self) -> Result<()> {
        ensure!(
            good_name(&self.user, 31) && self.user != "root",
            "user names use a-z, 0-9 and -, starting with a letter"
        );
        ensure!(
            good_name(&self.hostname, 63),
            "PC names use a-z, 0-9 and -, starting with a letter"
        );
        ensure!(!self.password.is_empty(), "the password is empty");
        ensure!(
            !self.timezone.contains("..") && !self.timezone.starts_with('/'),
            "bad time zone"
        );
        ensure!(
            self.keymap
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)),
            "bad keyboard layout"
        );
        Ok(())
    }
}

/// How many more partitions a disk can get. Old partition tables have room for four; UEFI PCs
/// need a new one.
fn slots(t: &serde_json::Value) -> usize {
    match t["label"].as_str() {
        Some("gpt") => 100,
        Some("dos") if bios::mode() => {
            let all = t["partitions"].as_array().into_iter().flatten();
            // Numbers from 5 are inside another one.
            let main = all.filter(|p| number_of(p).is_some_and(|n| n < 5)).count();
            4_usize.saturating_sub(main)
        }
        _ => 0,
    }
}

/// The 3 in "/dev/sda3" or "/dev/nvme0n1p3".
fn number_of(p: &serde_json::Value) -> Option<u32> {
    let node = p["node"].as_str()?;
    node[node.trim_end_matches(|c: char| c.is_ascii_digit()).len()..]
        .parse()
        .ok()
}

pub fn table_of(disk: &str) -> Result<serde_json::Value> {
    let j: serde_json::Value = serde_json::from_str(&sys::run("sfdisk", &["--json", disk])?)?;
    Ok(j["partitiontable"].clone())
}

/// The biggest gap between partitions: first sector, sectors, and bytes in a sector.
fn gap(disk: &str) -> Option<(u64, u64, u64)> {
    let t = table_of(disk).ok()?;
    if slots(&t) < 2 {
        return None;
    }
    let sector = t["sectorsize"].as_u64().unwrap_or(512);
    let mut used: Vec<(u64, u64)> = t["partitions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["start"].as_u64()?, p["size"].as_u64()?)))
        .collect();
    used.sort_unstable();
    // Old tables do not say where they end: at the end of the disk, and never behind 2 TB.
    let last = match t["lastlba"].as_u64() {
        Some(l) => l,
        None => (sys::run("blockdev", &["--getsz", disk])
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()?)
        .min(u64::from(u32::MAX))
        .checked_sub(1)?,
    };
    used.push((last + 1, 0));
    let mb = (1 << 20) / sector;
    let mut at = t["firstlba"].as_u64().unwrap_or(mb);
    let mut best = (0, 0);
    for (start, len) in used {
        let from = at.next_multiple_of(mb);
        let room = (start / mb * mb).saturating_sub(from);
        if room > best.1 {
            best = (from, room);
        }
        at = at.max(start + len);
    }
    Some((best.0, best.1, sector))
}

fn largest_gap(disk: &str) -> Option<u64> {
    gap(disk).map(|(_, len, sector)| len * sector)
}

/// The lines of a small table, split at `|`. Lines with `#` are comments.
fn table(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| l.split('|').map(str::trim).collect())
}

/// As in extras.txt.
const EDITIONS: [&str; 2] = ["home", "server"];

/// The package groups of an edition (0 home, 1 server), without packages this catalog does not
/// have. `alone`: only those that are on this drive.
fn groups(edition: usize, alone: bool) -> Result<Vec<Group>> {
    let catalog = catalog::Catalog::open(Path::new(CATALOG))?;
    let mut out: Vec<Group> = Vec::new();
    let mut skip = false;
    for l in table(include_str!("extras.txt")) {
        let (kind, name) = l[0].split_at(1);
        let name = name.trim().to_owned();
        if kind == "=" {
            skip = l.get(1).is_some_and(|e| *e != EDITIONS[edition]);
        }
        if skip {
            continue;
        }
        if kind == "=" {
            out.push(Group {
                name,
                open: false,
                items: Vec::new(),
            });
        } else if let Some(g) = out.last_mut() {
            let on = kind == "+";
            let about = l.get(1).copied().unwrap_or_default().to_owned();
            g.items.push(Pick { name, about, on });
        }
    }
    let names: Vec<String> = out
        .iter()
        .flat_map(|g| g.items.iter().map(|i| i.name.clone()))
        .collect();
    let mut there = catalog.look_up(&names)?.into_iter();
    for g in &mut out {
        g.items.retain(|_| {
            there
                .next()
                .flatten()
                .is_some_and(|p| !alone || p.paths.iter().all(|p| packed::has(p)))
        });
    }
    out.retain(|g| !g.items.is_empty());
    Ok(out)
}

/// Time zones as (id, city, country and notes).
fn zones() -> Result<Vec<(String, String, String)>> {
    let dir = Path::new(ZONES);
    let read = |f: &str| fs::read_to_string(dir.join(f)).with_context(|| format!("reading {f}"));
    let countries = read("iso3166.tab")?;
    let countries: HashMap<&str, &str> = countries
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .collect();
    let mut out = vec![(utc(), utc(), "World time".to_owned())];
    for l in read("zone.tab")?.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = l.split('\t').collect();
        let [code, _, id, ..] = f[..] else { continue };
        let city = id.rsplit('/').next().unwrap_or(id).replace('_', " ");
        let country = countries.get(code).copied().unwrap_or(code);
        let note = f.get(3).map(|n| format!(", {n}")).unwrap_or_default();
        out.push((id.to_owned(), city, format!("{country}{note}")));
    }
    out[1..].sort_by(|a, b| a.1.cmp(&b.1));
    Ok(out)
}

/// Uses a keyboard layout right away, so that the password is typed with it.
fn use_keyboard(name: &str) -> Result<()> {
    let map = fs::read(Path::new("/share/keymaps").join(format!("{name}.bmap")))?;
    let mut child = Command::new("busybox")
        .arg("loadkmap")
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    child.stdin.take().context("no input")?.write_all(&map)?;
    child.wait()?;
    Ok(())
}

struct Place {
    disk: String,
    space: Space,
    /// Such as "Samsung SSD 980, 500 GB".
    label: String,
    holds: String,
}

fn places() -> Result<Vec<Place>> {
    let mut out = Vec::new();
    for d in disks::disks() {
        let model = if d.model.is_empty() { "Disk" } else { &d.model };
        let kind = if d.usb { ", USB" } else { "" };
        let label = format!("{model}, {}{kind}", size(d.size));
        let holds = disks::holds(&d.dev);
        if let Some(gap) = largest_gap(&d.dev).filter(|g| *g > SMALLEST + BOOT_SIZE)
            && !holds.is_empty()
        {
            out.push(Place {
                disk: d.dev.clone(),
                space: Space::Free,
                label: format!("{} free on {label}", size(gap)),
                holds: holds.clone(),
            });
        }
        let parts = disks::parts(&d.dev);
        if parts.len() > 1 && table_of(&d.dev).is_ok_and(|t| slots(&t) > 0) {
            for p in parts.iter().filter(|p| p.size > SMALLEST + BOOT_SIZE) {
                out.push(Place {
                    disk: d.dev.clone(),
                    space: Space::Part(p.number),
                    label: format!("partition {} ({}) of {label}", p.number, size(p.size)),
                    holds: p.kind.unwrap_or("unknown data").to_owned(),
                });
            }
        }
        if d.size > SMALLEST + BOOT_SIZE {
            out.push(Place {
                disk: d.dev,
                space: Space::Whole,
                label,
                holds,
            });
        }
    }
    ensure!(
        !out.is_empty(),
        "no disk with at least {} was found",
        size(SMALLEST + BOOT_SIZE)
    );
    Ok(out)
}

const STEPS: [&str; 7] = [
    "Edition",
    "Disk",
    "Keyboard",
    "Time zone",
    "Account",
    "Packages",
    "Install",
];

/// Asks everything, one page at a time. Esc goes back a page and keeps the answers.
fn questions() -> Result<Option<Answers>> {
    let places = places()?;
    let keyboards: Vec<Vec<&str>> = table(include_str!("keyboards.txt")).collect();
    let zones = zones()?;
    // Without internet only the edition on the drive can be installed.
    let alone = packed::alone();
    let only = alone && packed::edition().is_some();
    let mut edition = usize::from(packed::edition().as_deref() == Some(EDITIONS[1]));
    let mut groups = groups(edition, alone)?;
    let mut fields = [
        Field::new("Your user name", "", "small letters, such as sam"),
        Field::secret("Password", "", "also needed for changes to the system"),
        Field::secret("Password again", "", ""),
        Field::new("Name of this PC", "revive", "as seen on your network"),
    ];
    let (mut place, mut keyboard, mut zone) = (0, 0, None);
    let mut at: usize = 1;
    let pairs = |v: Vec<(String, String)>| v;
    loop {
        let page = |title: &str, about: &str| {
            window::page(title, about);
            window::steps(&STEPS, at.saturating_sub(1));
        };
        let next = match at {
            0 => return Ok(None),
            1 => {
                page(
                    "What is this PC for?",
                    if only {
                        "This drive has one edition. With internet, both can be chosen."
                    } else {
                        "Both can become the other later."
                    },
                );
                let mut items = vec![
                    ("Home".to_owned(), "Desktop, apps and games".to_owned()),
                    (
                        "Server".to_owned(),
                        "No desktop. You log in from another PC".to_owned(),
                    ),
                ];
                if only {
                    items = vec![items.swap_remove(edition)];
                }
                let pick = window::list("", &items, if only { 0 } else { edition })?;
                if let Some(i) = pick.filter(|i| !only && *i != edition) {
                    edition = i;
                    groups = self::groups(edition, alone)?;
                }
                pick.is_some()
            }
            2 => {
                page(
                    "Where should ReviveOS go?",
                    "Nothing is changed until the last step.",
                );
                let items = places.iter().map(|p| match p.space {
                    Space::Free => (
                        "Install alongside".to_owned(),
                        format!("Keeps {}. Uses {}", p.holds, p.label),
                    ),
                    Space::Part(_) => (
                        "Replace one partition".to_owned(),
                        format!("DELETES {}. Only {}", p.holds, p.label),
                    ),
                    Space::Whole if p.holds.is_empty() => (
                        "Use this disk".to_owned(),
                        format!("{}. It is empty", p.label),
                    ),
                    Space::Whole => (
                        "Erase this disk".to_owned(),
                        format!("DELETES {}. {}", p.holds, p.label),
                    ),
                });
                let pick = window::list("", &pairs(items.collect()), place)?;
                place = pick.unwrap_or(place);
                pick.is_some()
            }
            3 => {
                page("Keyboard", "");
                let items = keyboards
                    .iter()
                    .map(|k| (k[1].to_owned(), String::new()))
                    .collect();
                let pick = window::list("", &pairs(items), keyboard)?;
                if let Some(i) = pick {
                    if i != keyboard {
                        zone = None;
                    }
                    keyboard = i;
                    let _ = use_keyboard(keyboards[i][0]);
                }
                pick.is_some()
            }
            4 => {
                page("Time zone", "Type a city or country.");
                let items = zones.iter().map(|z| (z.1.clone(), z.2.clone())).collect();
                let guess = keyboards[keyboard].get(2).copied().unwrap_or_default();
                let start = zone
                    .or_else(|| zones.iter().position(|z| z.0 == guess))
                    .unwrap_or(0);
                let pick = window::list("", &pairs(items), start)?;
                zone = pick.or(zone);
                pick.is_some()
            }
            5 => {
                page("Your account", "");
                window::form(&mut fields, |f| {
                    let rule = "use a-z, 0-9 and -, starting with a letter";
                    if !good_name(&f[0].value, 31) {
                        Some((0, rule.into()))
                    } else if taken(&f[0].value) {
                        Some((0, "the system uses this name itself".into()))
                    } else if f[1].value.is_empty() {
                        Some((1, "cannot be empty".into()))
                    } else if f[1].value != f[2].value {
                        Some((2, "not the same as above".into()))
                    } else if !good_name(&f[3].value, 63) {
                        Some((3, rule.into()))
                    } else {
                        None
                    }
                })?
            }
            6 => {
                page("Packages", "You can add and remove these later with pkg.");
                window::chooser(&mut groups)?
            }
            _ => {
                page("Ready to install", "");
                let p = &places[place];
                let extras: usize = groups
                    .iter()
                    .map(|g| g.items.iter().filter(|i| i.on).count())
                    .sum();
                let zone = zone.map_or("UTC", |z| zones[z].1.as_str());
                for (name, value) in [
                    ("Edition", ["Home", "Server"][edition].to_owned()),
                    ("Disk", p.label.clone()),
                    ("Keyboard", keyboards[keyboard][1].to_owned()),
                    ("Time zone", zone.to_owned()),
                    (
                        "Account",
                        format!("{} on {}", fields[0].value, fields[3].value),
                    ),
                    ("Packages", format!("{extras} besides the system itself")),
                ] {
                    window::say(&format!("{name:<12} {value}"), Some(window::Mark::Note));
                }
                say!();
                let go = match (p.space, p.holds.is_empty()) {
                    (Space::Free, _) => {
                        ui::good(&format!("Stays as it is: {}", p.holds));
                        Button::new("Install")
                    }
                    (Space::Part(_), _) => {
                        ui::warn(&format!(
                            "This deletes {} on {}. It cannot be undone. The other partitions stay.",
                            p.holds, p.label
                        ));
                        Button::risky("Delete it and install")
                    }
                    (Space::Whole, true) => Button::new("Install"),
                    (Space::Whole, false) => {
                        ui::warn(&format!(
                            "This deletes everything on this disk, including {}. It cannot be undone.",
                            p.holds
                        ));
                        Button::risky("Erase disk and install")
                    }
                };
                if window::buttons("", &[Button::new("Go back"), go], None)? == Some(1) {
                    break;
                }
                false
            }
        };
        at = if next { at + 1 } else { at - 1 };
    }
    let p = &places[place];
    let [user, password, _, hostname] = fields.map(|f| f.value);
    Ok(Some(Answers {
        disk: p.disk.clone(),
        space: p.space,
        hostname,
        user,
        password,
        timezone: zone.map_or_else(utc, |z| zones[z].0.clone()),
        keymap: keyboards[keyboard][0].to_owned(),
        server: String::new(),
        extras: groups
            .into_iter()
            .flat_map(|g| g.items)
            .filter(|i| i.on)
            .map(|i| i.name)
            .collect(),
    }))
}

/// Names that belong to the system.
fn taken(name: &str) -> bool {
    const NAMES: [&str; 21] = [
        "root",
        "bin",
        "daemon",
        "sys",
        "adm",
        "tty",
        "disk",
        "lp",
        "mem",
        "kmem",
        "wheel",
        "cdrom",
        "dialout",
        "floppy",
        "tape",
        "video",
        "audio",
        "input",
        "users",
        "nobody",
        "messagebus",
    ];
    NAMES.contains(&name) || name.starts_with("systemd-")
}

const STAGES: [&str; 5] = ["Disk", "ReviveOS", "Packages", "Settings", "Boot files"];

pub fn main(args: &[String]) -> Result<()> {
    ensure!(sys::is_root(), "the installer needs administrator rights");
    ensure!(
        Path::new(CATALOG).exists(),
        "install from the ReviveOS USB drive or its rescue system"
    );
    let file = args
        .iter()
        .position(|a| a == "--answers")
        .and_then(|i| args.get(i + 1));
    if let Some(f) = file {
        let a: Answers = serde_json::from_slice(&fs::read(f)?).context("reading the answers")?;
        a.check()?;
        packed::or_internet()?;
        install(&a)?;
        ui::title("ReviveOS is installed");
        return Ok(());
    }
    // From the menu the window is open already.
    let opened = if window::is_open() {
        None
    } else {
        window::open()
    };
    ensure!(
        window::is_open(),
        "this terminal is too small or cannot show the installer. It needs 80x24 characters"
    );
    window::page("Install ReviveOS", "");
    packed::or_internet()?;
    let Some(a) = questions()? else { return Ok(()) };
    a.check()?;
    window::page("Installing ReviveOS", "Leave the PC on.");
    window::steps(&STAGES, 0);
    packed::or_internet()?;
    install(&a)?;
    window::page("ReviveOS is installed", "");
    ui::good("Everything is in place.");
    say!(
        "After the restart, log in as {}. {}",
        a.user,
        if bios::mode() {
            "Take out the USB drive or CD when the screen goes black."
        } else {
            "You can take out the USB drive then."
        }
    );
    let b = [Button::new("Restart now"), Button::new("Stay in Revive")];
    if window::buttons("", &b, Some((15, 0)))? == Some(0) {
        window::page("Restarting", "");
        // Also when the USB drive is still there and comes first in the PC's boot list.
        crate::boot::start_disk_next();
        sys::reboot(false)?;
    }
    drop(opened);
    Ok(())
}

/// Installs the chosen packages. A problem with one must not stop the installation or
/// take the others with it.
fn extras(store: &mut Store, catalog: &catalog::Catalog, names: &[String]) -> Vec<App> {
    if names.is_empty() {
        return Vec::new();
    }
    let found = catalog.look_up(names).unwrap_or_else(|e| {
        ui::warn(&format!("Your packages could not be looked up: {e:#}"));
        Vec::new()
    });
    let (closed, open): (Vec<_>, Vec<_>) = found.into_iter().flatten().partition(|p| p.closed);
    // The open ones download together, which is much faster.
    let mut groups = vec![open];
    groups.extend(closed.into_iter().map(|p| vec![p]));
    let mut apps = Vec::new();
    for g in groups.into_iter().filter(|g| !g.is_empty()) {
        let names: Vec<String> = g.iter().map(|p| p.name.clone()).collect();
        match pkg::to_apps(store, catalog, g) {
            Ok(a) => apps.extend(a),
            Err(e) => ui::warn(&format!(
                "Not installed: {} ({e:#}). Try later with pkg install.",
                names.join(", ")
            )),
        }
    }
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    apps
}

/// The lines for sfdisk that make our partitions from `first` on, `len` sectors in total.
fn new_parts(gpt: bool, first: u64, len: u64, sector: u64) -> String {
    let (mut at, end) = (first, first + len);
    let mut out = String::new();
    if gpt && bios::mode() {
        let one = (1 << 20) / sector;
        out += &format!(
            "start={at}, size={one}, type=21686148-6449-6E6F-744E-656564454649, name=\"{}\"\n",
            bios::ROOM
        );
        at += one;
    }
    let boot = BOOT_SIZE / sector;
    let (a, b) = if gpt {
        (
            "type=U, name=\"ReviveOS boot\"",
            "type=L, name=\"ReviveOS\"",
        )
    } else {
        ("type=c", "type=83")
    };
    out += &format!("start={at}, size={boot}, {a}\n");
    at += boot;
    out + &format!("start={at}, size={}, {b}\n", end - at)
}

/// Writes our new partitions into the disk's table.
fn divide(disk: &str, space: Space) -> Result<()> {
    let append = ["--append", "--wipe-partitions", "always", disk];
    let t = table_of(disk).unwrap_or_default();
    let gpt = t["label"] == "gpt";
    match space {
        Space::Whole => {
            let sectors: u64 = sys::run("blockdev", &["--getsz", disk])?.trim().parse()?;
            // Some old PCs only start from disks with an old partition table. It cannot
            // describe more than 2 TB.
            let gpt = !bios::mode() || sectors > u64::from(u32::MAX);
            let sector: u64 = sys::run("blockdev", &["--getss", disk])?.trim().parse()?;
            let mb = (1 << 20) / sector;
            // The last megabyte holds the copy of a new partition table.
            let len = (sectors * 512 / sector) / mb * mb - 2 * mb;
            let _ = sys::run("wipefs", &["-a", disk]);
            sys::feed(
                "sfdisk",
                &["--wipe", "always", "--wipe-partitions", "always", disk],
                &format!(
                    "label: {}\n{}",
                    if gpt { "gpt" } else { "dos" },
                    new_parts(gpt, mb, len, sector)
                ),
            )?;
        }
        Space::Free => {
            let (first, len, sector) =
                gap(disk).context("this disk has no room for more partitions")?;
            ensure!(
                len * sector > SMALLEST + BOOT_SIZE,
                "not enough free space on {disk}"
            );
            sys::feed("sfdisk", &append, &new_parts(gpt, first, len, sector))?;
        }
        Space::Part(number) => {
            ensure!(slots(&t) > 0, "{disk} has no room for one more partition");
            let sector = t["sectorsize"].as_u64().unwrap_or(512);
            let old = t["partitions"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| number_of(p) == Some(number))
                .with_context(|| format!("{disk} has no partition {number}"))?;
            ensure!(
                gpt || (number < 5 && !["5", "f"].contains(&old["type"].as_str().unwrap_or("f"))),
                "partition {number} is inside or around another one"
            );
            let (start, len) = old["start"]
                .as_u64()
                .zip(old["size"].as_u64())
                .context("the partition table is not readable")?;
            // The new ones stay exactly inside the old one, at full megabytes.
            let mb = (1 << 20) / sector;
            let first = start.next_multiple_of(mb);
            let end = (start + len) / mb * mb;
            ensure!(
                end > first && (end - first) * sector > SMALLEST + BOOT_SIZE,
                "partition {number} is too small"
            );
            sys::run("sfdisk", &["--delete", disk, &number.to_string()])?;
            sys::feed(
                "sfdisk",
                &append,
                &new_parts(gpt, first, end - first, sector),
            )?;
        }
    }
    Ok(())
}

/// Creates the two partitions and returns (boot, system).
fn partition(disk: &str, space: Space) -> Result<(PathBuf, PathBuf)> {
    let place = |p: &serde_json::Value| Some((p["start"].as_u64()?, p["size"].as_u64()?));
    let all = |t: &serde_json::Value| t["partitions"].as_array().cloned().unwrap_or_default();
    let before: Vec<_> = table_of(disk)
        .map(|t| all(&t).iter().filter_map(place).collect())
        .unwrap_or_default();
    let whole = matches!(space, Space::Whole);
    divide(disk, space)?;
    let begin = Instant::now();
    loop {
        // Only the ones just made, never those of an older ReviveOS next to them. They are in
        // this order: boot, system. Without UEFI, a tiny one for the start program is first.
        let mut new: Vec<_> = all(&table_of(disk)?)
            .iter()
            .filter(|p| p["name"] != bios::ROOM)
            .filter_map(|p| Some((place(p)?, PathBuf::from(p["node"].as_str()?))))
            .filter(|(at, node)| (whole || !before.contains(at)) && node.exists())
            .collect();
        new.sort();
        let mut new = new.into_iter().map(|(_, node)| node);
        if let (Some(b), Some(r)) = (new.next(), new.next()) {
            return Ok((b, r));
        }
        ensure!(
            begin.elapsed() < Duration::from_secs(10),
            "the new partitions did not appear"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub fn install(a: &Answers) -> Result<()> {
    window::step(0);
    say!("\nPreparing {}...", a.disk);
    let (boot_dev, root_dev) = partition(&a.disk, a.space)?;
    let (b, r) = (boot_dev.to_string_lossy(), root_dev.to_string_lossy());
    sys::run("mkfs.fat", &["-F", "32", "-n", "REVIVE", &b])?;
    sys::run("mkfs.btrfs", &["-q", "-f", "-L", "ReviveOS", &r])?;
    {
        let top = Mounted::new(&root_dev, "/run/top", "btrfs", 0, "")?;
        for s in ["@", "@home", "@nix"] {
            sys::run(
                "btrfs",
                &[
                    "-q",
                    "subvolume",
                    "create",
                    &top.0.join(s).to_string_lossy(),
                ],
            )?;
        }
    }
    let root_id = btrfs_id(&root_dev).context("the new disk is not readable")?;
    let boot_id = fat_id(&boot_dev).context("the new boot partition is not readable")?;
    let target = Path::new(TARGET);
    let opts = "compress=zstd:1,subvol=";
    let _root = Mounted::new(
        &root_dev,
        target,
        "btrfs",
        libc::MS_NOATIME,
        &format!("{opts}@"),
    )?;
    let _nix = Mounted::new(
        &root_dev,
        target.join("nix"),
        "btrfs",
        libc::MS_NOATIME,
        &format!("{opts}@nix"),
    )?;
    let _home = Mounted::new(
        &root_dev,
        target.join("home"),
        "btrfs",
        libc::MS_NOATIME,
        &format!("{opts}@home"),
    )?;
    let boot = Mounted::new(&boot_dev, target.join("boot"), "vfat", 0, "umask=0077")?;

    let system = System::new(target);
    let catalog = catalog::import(target, Path::new(CATALOG))?;
    let mut v = Version {
        number: 1,
        system: 1,
        created: now(),
        reason: "installed ReviveOS".into(),
        catalog: catalog.header.id,
        base: catalog.header.base.clone(),
        apps: Vec::new(),
    };
    let mut store = Store::open(target)?;
    window::step(1);
    store.fetch(&v.base.paths())?;
    pkg::firmware(&system, &mut store, &v)?;
    window::step(2);
    v.apps = extras(&mut store, &catalog, &a.extras);
    window::step(3);
    say!("Setting up the system...");
    system.create(&v, Path::new("/bin/revive"))?;
    system.set_current(1)?;
    let fish = v.apps.iter().any(|a| a.name == "fish");
    settings(target, a, &root_id, &boot_id, fish)?;
    crate::services::enable(target, &v.apps)?;

    window::step(4);
    say!("Writing the boot files...");
    let b = Boot {
        sys: &system,
        esp: boot.0.clone(),
        root_uuid: root_id,
    };
    let menu = store
        .on_disk(&v.base.systemd)
        .join("lib/systemd/boot/efi/systemd-bootx64.efi");
    b.install_menu(&fs::read(menu)?)?;
    b.write(&v, true)?;
    match disks::rescue_image() {
        Ok(image) => b.install_rescue(&image)?,
        Err(e) => ui::warn(&format!(
            "Revive could not be put on the disk ({e:#}). Keep your USB drive."
        )),
    }
    let (disk, number) = disks::split_partition(&boot_dev)?;
    if bios::mode() {
        // On a disk with other systems, the one that started before stays in the menu.
        bios::install(&disk, &boot.0, !matches!(a.space, Space::Whole))?;
    } else if let Err(e) = crate::boot::register(&disk, number) {
        ui::warn(&format!(
            "The PC's own boot list could not be changed ({e:#}). It should still start."
        ));
    }
    store::sync(target)?;
    store::sync(&boot.0)
}

fn put(path: &Path, text: &str, mode: u32) -> Result<()> {
    write_atomic(path, text.as_bytes())?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    Ok(())
}

pub fn fstab(root_id: &str, boot_id: &str) -> String {
    let sub = |s: &str| format!("UUID={root_id} {s} btrfs noatime,compress=zstd:1,subvol=");
    format!(
        "# The boot partition is only open while it is being used, so a crash cannot damage it.\n{}@ 0 0\n{}@nix 0 0\n{}@home 0 0\nUUID={boot_id} /boot vfat umask=0077,noauto,x-systemd.automount,x-systemd.idle-timeout=20 0 2\n",
        sub("/"),
        sub("/nix"),
        sub("/home")
    )
}

fn settings(target: &Path, a: &Answers, root_id: &str, boot_id: &str, fish: bool) -> Result<()> {
    let etc = target.join("etc");
    fs::create_dir_all(&etc)?;
    put(&etc.join("fstab"), &fstab(root_id, boot_id), 0o644)?;
    put(&etc.join("hostname"), &format!("{}\n", a.hostname), 0o644)?;
    {
        // The new system's own tools finish the job from inside it.
        let _run = Mounted::new("tmpfs", target.join("run"), "tmpfs", 0, "mode=0755")?;
        let _dev = Mounted::new("/dev", target.join("dev"), "", sys::BIND, "")?;
        let _proc = Mounted::new("proc", target.join("proc"), "proc", 0, "")?;
        sys::run(
            "chroot",
            &[
                TARGET,
                "/nix/revive/versions/1/bin/revive",
                "activate-install",
                "1",
            ],
        )?;
    }
    fs::create_dir_all(target.join("sys"))?;
    let zone = format!("/etc/zoneinfo/{}", a.timezone);
    store::remove(&etc.join("localtime"))?;
    symlink(zone, etc.join("localtime"))?;
    if !a.keymap.is_empty() && a.keymap != "us" {
        put(
            &etc.join("vconsole.conf"),
            &format!("KEYMAP={}\n", a.keymap),
            0o644,
        )?;
    }
    if !a.server.is_empty() {
        let conf = etc.join("revive/revive.conf");
        let text = fs::read_to_string(&conf)?
            .replace("\nserver =\n", &format!("\nserver = {}\n", a.server));
        put(&conf, &text, 0o644)?;
    }
    if let Some((file, text)) = net::saved_wifi() {
        put(&target.join(file), &text, 0o600)?;
    }
    // The ids that containers without root use inside; useradd continues after these.
    for f in ["subuid", "subgid"] {
        put(&etc.join(f), &format!("{}:100000:65536\n", a.user), 0o644)?;
    }
    let shell = if fish { activate::FISH } else { "/bin/bash" };
    add_user(target, &a.user, &hash_password(&a.password)?, shell)
}

fn hash_password(p: &str) -> Result<String> {
    ensure!(
        !p.contains(['\n', '\0']),
        "the password has a character that cannot be typed at login"
    );
    let h = sys::feed("mkpasswd", &["-m", "sha512", "-P", "0"], &format!("{p}\n"))?;
    let h = h.trim();
    ensure!(
        h.starts_with("$6$") && h.len() > 90,
        "the password could not be stored safely"
    );
    Ok(h.to_owned())
}

fn add_user(target: &Path, name: &str, hash: &str, shell: &str) -> Result<()> {
    let etc = target.join("etc");
    let read =
        |f: &str| fs::read_to_string(etc.join(f)).with_context(|| format!("reading /etc/{f}"));
    if read("passwd")?
        .lines()
        .any(|l| l.split(':').next() == Some(name))
    {
        bail!("the user name {name} is used by the system itself. Choose another");
    }
    let day = now() / 86400;
    put(
        &etc.join("passwd"),
        &format!(
            "{}{name}:x:1000:1000::/home/{name}:{shell}\n",
            read("passwd")?
        ),
        0o644,
    )?;
    put(
        &etc.join("shadow"),
        &format!("{}{name}:{hash}:{day}:0:99999:7:::\n", read("shadow")?),
        0o600,
    )?;
    const GROUPS: [&str; 9] = [
        "wheel",
        "audio",
        "video",
        "input",
        "render",
        "kvm",
        "dialout",
        "networkmanager",
        "systemd-journal",
    ];
    let join = |text: String, extra: &str| -> String {
        let mut out: String = text
            .lines()
            .map(|l| {
                let member = l.split(':').next().is_some_and(|g| GROUPS.contains(&g));
                match (member, l.ends_with(':')) {
                    (true, true) => format!("{l}{name}\n"),
                    (true, false) => format!("{l},{name}\n"),
                    (false, _) => format!("{l}\n"),
                }
            })
            .collect();
        out += extra;
        out
    };
    put(
        &etc.join("group"),
        &join(read("group")?, &format!("{name}:x:1000:\n")),
        0o644,
    )?;
    put(
        &etc.join("gshadow"),
        &join(read("gshadow")?, &format!("{name}:!::\n")),
        0o600,
    )?;
    let home = target.join("home").join(name);
    fs::create_dir_all(&home)?;
    fs::set_permissions(&home, fs::Permissions::from_mode(0o700))?;
    chown(&home, Some(1000), Some(1000))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_complete() {
        for l in table(include_str!("extras.txt")) {
            if l[0].starts_with('=') {
                assert!(l.get(1).is_none_or(|e| EDITIONS.contains(e)), "{l:?}");
            } else {
                assert_eq!(l.len(), 2, "{l:?}");
            }
            assert!(
                ["= ", "+ ", "- "].iter().any(|k| l[0].starts_with(k)),
                "{l:?}"
            );
        }
        assert!(table(include_str!("keyboards.txt")).all(|l| l.len() == 3));
        assert!(taken("systemd-network") && taken("root") && !taken("sam"));
    }

    /// Replacing one partition must not move or change any other.
    #[test]
    fn one_partition() -> Result<()> {
        let file = std::env::temp_dir().join(format!("revive-parts-{}", std::process::id()));
        fs::File::create(&file)?.set_len(100 << 30)?;
        let disk = file.to_string_lossy().into_owned();
        let old = "label: gpt\nsize=4GiB, type=U\nsize=50GiB, type=L\nsize=16MiB\nsize=30GiB\n";
        sys::feed("sfdisk", &[&disk], old)?;
        let all = |t: serde_json::Value| t["partitions"].as_array().cloned().unwrap_or_default();
        let before = all(table_of(&disk)?);
        assert!(divide(&disk, Space::Part(1)).is_err(), "too small");
        assert!(divide(&disk, Space::Part(9)).is_err(), "not there");
        assert_eq!(all(table_of(&disk)?), before, "a refusal changes nothing");
        divide(&disk, Space::Part(4))?;
        let after = all(table_of(&disk)?);
        fs::remove_file(&file)?;
        assert_eq!(after[..3], before[..3], "the others stay as they were");
        let at = |p: &serde_json::Value, k: &str| p[k].as_u64().unwrap_or_default();
        let (from, to) = (
            at(&before[3], "start"),
            at(&before[3], "start") + at(&before[3], "size"),
        );
        let new = &after[3..];
        assert_eq!(new.len(), 2);
        assert_eq!(at(&new[0], "size") * 512, BOOT_SIZE);
        assert!(
            new.iter()
                .all(|p| at(p, "start") >= from && at(p, "start") + at(p, "size") <= to)
        );
        Ok(())
    }

    #[test]
    fn names() {
        assert!(good_name("my-pc2", 63));
        for bad in ["", "2pc", "Pc", "pc-", "a b", "a:b", "ä"] {
            assert!(!good_name(bad, 63), "{bad}");
        }
    }
}
