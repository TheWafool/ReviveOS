//! Installs ReviveOS over the internet.

use crate::boot::Boot;
use crate::catalog;
use crate::disks::{self, TARGET, fat_id};
use crate::init::btrfs_id;
use crate::store::{self, Store, write_atomic};
use crate::sys::{self, Mounted};
use crate::ui::{self, size};
use crate::version::{System, Version, now};
use crate::{net, pkg};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::{PermissionsExt, chown, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const CATALOG: &str = "/revive/catalog.zst";
const BOOT_SIZE: u64 = 1 << 30;
const SMALLEST: u64 = 12 << 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Space {
    /// Erase the whole disk.
    Whole,
    /// Use only the free space and leave every existing partition alone.
    Free,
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

/// The biggest gap between partitions, in bytes. `None` if the disk has no GPT.
fn largest_gap(disk: &str) -> Option<u64> {
    let j: serde_json::Value =
        serde_json::from_str(&sys::run("sfdisk", &["--json", disk]).ok()?).ok()?;
    let t = &j["partitiontable"];
    if t["label"] != "gpt" {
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
    used.push((t["lastlba"].as_u64()? + 1, 0));
    let mut at = t["firstlba"].as_u64()?;
    let mut best = 0;
    for (start, len) in used {
        best = best.max(start.saturating_sub(at));
        at = at.max(start + len);
    }
    Some(best * sector)
}

fn questions() -> Result<Option<Answers>> {
    let mut choices = Vec::new();
    let mut items = Vec::new();
    for d in disks::disks() {
        let kind = if d.usb { "USB, " } else { "" };
        if let Some(gap) = largest_gap(&d.dev).filter(|g| *g > SMALLEST + BOOT_SIZE) {
            items.push((
                format!("{} - use {} of free space", d.dev, size(gap)),
                format!(
                    "{} ({kind}{}). Keeps everything on it.",
                    d.model,
                    size(d.size)
                ),
            ));
            choices.push((d.dev.clone(), Space::Free));
        }
        if d.size > SMALLEST + BOOT_SIZE {
            items.push((
                format!("{} - ERASE the whole disk", d.dev),
                format!(
                    "{} ({kind}{}). Deletes everything on it.",
                    d.model,
                    size(d.size)
                ),
            ));
            choices.push((d.dev, Space::Whole));
        }
    }
    ensure!(
        !items.is_empty(),
        "no disk with at least {} was found",
        size(SMALLEST + BOOT_SIZE)
    );
    let Some(i) = ui::menu("Where should ReviveOS go?", &items)? else {
        return Ok(None);
    };
    let (disk, space) = choices.swap_remove(i);
    println!();
    let hostname = loop {
        let h = ui::ask("Name for this PC", "revive")?;
        if good_name(&h, 63) {
            break h;
        }
        ui::bad("Use a-z, 0-9 and -, starting with a letter.");
    };
    let user = loop {
        let u = ui::ask("Your user name", "")?;
        if good_name(&u, 31) && u != "root" {
            break u;
        }
        ui::bad("Use a-z, 0-9 and -, starting with a letter.");
    };
    let password = loop {
        let p = ui::password("Password")?;
        if p.is_empty() {
            ui::bad("The password cannot be empty.");
        } else if p != ui::password("Same password again")? {
            ui::bad("They were different. Try again.");
        } else {
            break p;
        }
    };
    let zones = Path::new("/share/zoneinfo");
    let timezone = loop {
        let z = ui::ask("Time zone, such as America/Los_Angeles", "UTC")?;
        if !z.contains("..") && !z.starts_with('/') && zones.join(&z).is_file() {
            break z;
        }
        ui::bad("Unknown time zone. The form is Region/City.");
    };
    let keymap = ui::ask("Keyboard layout, such as us, uk, de or fr", "us")?;
    Ok(Some(Answers {
        disk,
        space,
        hostname,
        user,
        password,
        timezone,
        keymap,
        server: String::new(),
    }))
}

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
    let answers = match file {
        Some(f) => serde_json::from_slice(&fs::read(f)?).context("reading the answers")?,
        None => {
            ui::title("Install ReviveOS");
            ensure!(
                Path::new("/sys/firmware/efi").exists(),
                "this PC started in old BIOS mode. Turn on UEFI in its firmware settings; BIOS-only PCs are not supported yet"
            );
            net::need_internet()?;
            let Some(a) = questions()? else { return Ok(()) };
            println!();
            let word = match a.space {
                Space::Whole => {
                    ui::warn(&format!(
                        "EVERYTHING on {} will be deleted. This cannot be undone.",
                        a.disk
                    ));
                    "erase"
                }
                Space::Free => {
                    println!(
                        "ReviveOS goes into the free space of {}. Existing partitions stay as they are.",
                        a.disk
                    );
                    "install"
                }
            };
            if ui::ask(&format!("Type {word} to continue"), "")? != word {
                println!("Nothing was changed.");
                return Ok(());
            }
            a
        }
    };
    answers.check()?;
    net::need_internet()?;
    install(&answers)?;
    ui::title("ReviveOS is installed");
    println!(
        "Take out the USB drive and restart. Log in as {}.",
        answers.user
    );
    Ok(())
}

/// Creates the two partitions and returns (boot, system).
fn partition(disk: &str, space: Space) -> Result<(PathBuf, PathBuf)> {
    let boot = format!("size={}, type=U, name=\"ReviveOS boot\"\n", BOOT_SIZE / 512);
    let root = "type=L, name=\"ReviveOS\"\n";
    match space {
        Space::Whole => {
            let _ = sys::run("wipefs", &["-a", disk]);
            sys::feed(
                "sfdisk",
                &["--wipe", "always", "--wipe-partitions", "always", disk],
                &format!("label: gpt\n{boot}{root}"),
            )?;
        }
        Space::Free => {
            let gap = largest_gap(disk)
                .context("this disk has an old partition table without room for ReviveOS")?;
            ensure!(
                gap > SMALLEST + BOOT_SIZE,
                "not enough free space on {disk}"
            );
            sys::feed(
                "sfdisk",
                &["--append", "--wipe-partitions", "always", disk],
                &format!("{boot}{root}"),
            )?;
        }
    }
    let begin = Instant::now();
    loop {
        let j: serde_json::Value = serde_json::from_str(&sys::run("sfdisk", &["--json", disk])?)?;
        let parts = j["partitiontable"]["partitions"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        // The last ones with our names are the ones just made.
        let find = |name: &str| -> Option<PathBuf> {
            let p = parts.iter().rev().find(|p| p["name"] == name)?;
            Some(PathBuf::from(p["node"].as_str()?)).filter(|p| p.exists())
        };
        if let (Some(b), Some(r)) = (find("ReviveOS boot"), find("ReviveOS")) {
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
    println!("\nPreparing {}...", a.disk);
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
    let v = Version {
        number: 1,
        system: 1,
        created: now(),
        reason: "installed ReviveOS".into(),
        catalog: catalog.header.id,
        base: catalog.header.base.clone(),
        apps: Vec::new(),
    };
    let mut store = Store::open(target)?;
    store.fetch(&v.base.paths())?;
    pkg::firmware(&system, &mut store, &v)?;
    println!("Setting up the system...");
    system.create(&v, Path::new("/bin/revive"))?;
    system.set_current(1)?;
    settings(target, a, &root_id, &boot_id)?;

    println!("Writing the boot files...");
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
    if let Err(e) = crate::boot::register(&disk, number) {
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

fn settings(target: &Path, a: &Answers, root_id: &str, boot_id: &str) -> Result<()> {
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
    add_user(target, &a.user, &hash_password(&a.password)?)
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

fn add_user(target: &Path, name: &str, hash: &str) -> Result<()> {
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
            "{}{name}:x:1000:1000::/home/{name}:/bin/bash\n",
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
    fn names() {
        assert!(good_name("my-pc2", 63));
        for bad in ["", "2pc", "Pc", "pc-", "a b", "a:b", "ä"] {
            assert!(!good_name(bad, 63), "{bad}");
        }
    }
}
