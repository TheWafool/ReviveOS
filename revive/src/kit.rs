//! The repair kit: a USB stick that starts Revive and other ISOs, stores files, and carries
//! the tools and the AI helper used here. Its folder is /revive-kit on the stick.

use crate::sys::{self, Mounted};
use crate::ui::{self, size};
use crate::vault::{self, Key};
use crate::window::{self, Button};
use crate::{disks, other, say};
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{DirBuilderExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

const AT: &str = "/run/stick";
const TOOLS: &str = "/run/kit";
const FOLDER: &str = "revive-kit";

/// The stick this rescue system was started from: a ready mounted partition.
#[derive(Clone)]
pub struct Stick {
    pub dev: PathBuf,
    pub at: PathBuf,
}

static STICK: Mutex<Option<Stick>> = Mutex::new(None);

/// Finds the stick and opens it read-only. Any Ventoy stick with our ISO on it counts.
pub fn stick() -> Option<Stick> {
    let mut known = STICK.lock().unwrap_or_else(PoisonError::into_inner);
    if known.is_some() || !crate::repair::in_rescue() {
        return known.clone();
    }
    // Another Revive, such as the one on the second screen, may have opened it already.
    if let Some(dev) = fs::read_to_string("/proc/mounts")
        .unwrap_or_default()
        .lines()
        .find_map(|l| {
            l.split_once(' ')
                .filter(|(_, r)| r.starts_with(&format!("{AT} ")))
        })
        .map(|(dev, _)| PathBuf::from(dev))
    {
        *known = Some(Stick { dev, at: AT.into() });
        return known.clone();
    }
    let _ = sys::run("modprobe", &["exfat"]);
    for dev in crate::init::block_devices() {
        let Some(info) = other::info(&dev) else {
            continue;
        };
        if !["exfat", "vfat", "ntfs"].contains(&info.kind.as_str()) {
            continue;
        }
        let Ok(m) = disks::open_any(&dev, AT, other::driver(&info.kind), sys::RDONLY) else {
            continue;
        };
        if m.0.0.join(FOLDER).is_dir() || image(&m.0.0).is_some() {
            // Stays open as long as this system runs.
            std::mem::forget(m);
            *known = Some(Stick { dev, at: AT.into() });
            return known.clone();
        }
    }
    None
}

/// Our newest ISO on the stick, with the place of its boot files.
pub fn image(at: &Path) -> Option<(PathBuf, u64, u64)> {
    images(at).pop()
}

/// All of our ISOs, the newest one last.
fn images(at: &Path) -> Vec<(PathBuf, u64, u64)> {
    let mut found: Vec<(std::time::SystemTime, PathBuf, u64, u64)> = isos(at)
        .into_iter()
        .filter_map(|p| {
            let (offset, size) = disks::efi_areas(&p)
                .into_iter()
                .find(|(o, _)| disks::fat_label(&p, *o).as_deref() == Some("REVIVE-ISO"))?;
            Some((fs::metadata(&p).ok()?.modified().ok()?, p, offset, size))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, p, o, s)| (p, o, s)).collect()
}

/// ISO files at the top of the stick and one folder down.
pub fn isos(at: &Path) -> Vec<PathBuf> {
    let list = |d: &Path| -> Vec<PathBuf> {
        fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                !p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .starts_with('.')
            })
            .collect()
    };
    let mut out = Vec::new();
    for p in list(at) {
        if p.is_dir() {
            out.extend(list(&p));
        } else {
            out.push(p);
        }
    }
    out.retain(|p| {
        p.extension()
            .is_some_and(|e| ["iso", "img"].iter().any(|x| e.eq_ignore_ascii_case(x)))
    });
    out.sort();
    out
}

/// Makes the kit's programs usable. They are read from the stick when they are needed.
pub fn attach() -> Result<bool> {
    if Path::new(TOOLS).join("bin").exists() {
        return Ok(true);
    }
    let Some(s) = stick() else { return Ok(false) };
    let file = s.at.join(FOLDER).join("tools.sqfs");
    if !file.exists() {
        return Ok(false);
    }
    let dev = sys::loop_device(&file, 0, 0)?;
    let m = Mounted::new(dev, TOOLS, "squashfs", sys::RDONLY, "").context("opening the tools")?;
    std::mem::forget(m);
    fs::create_dir_all("/nix/store")?;
    for e in fs::read_dir(Path::new(TOOLS).join("store"))?.flatten() {
        let to = Path::new("/nix/store").join(e.file_name());
        if fs::symlink_metadata(&to).is_err() {
            symlink(e.path(), to)?;
            continue;
        }
        // The rescue system leaves out glibc's character sets, which the registry tools need.
        let (own, full) = (to.join("lib/gconv"), e.path().join("lib/gconv"));
        if full.is_dir() && to.join("lib").is_dir() && !own.exists() {
            symlink(full, own)?;
        }
    }
    // What Revive has itself stays; the rest is added.
    for e in fs::read_dir(Path::new(TOOLS).join("bin"))?.flatten() {
        let to = Path::new("/bin").join(e.file_name());
        let busybox = fs::read_link(&to).is_ok_and(|l| l == Path::new("busybox"));
        if busybox {
            fs::remove_file(&to)?;
        }
        if busybox || fs::symlink_metadata(&to).is_err() {
            symlink(e.path(), to)?;
        }
    }
    Ok(true)
}

/// For everything that needs a program of the kit.
pub fn need() -> Result<()> {
    ensure!(
        attach()?,
        "this needs the ReviveOS repair stick, with its tools"
    );
    Ok(())
}

/// Writes to the stick are only possible inside this.
pub fn writable<T>(job: impl FnOnce(&Path) -> Result<T>) -> Result<T> {
    let s = stick().context("the repair stick was not found")?;
    let at = s.at.to_string_lossy().into_owned();
    sys::run("mount", &["-o", "remount,rw", &at]).context("the stick is write protected")?;
    let r = job(&s.at);
    let _ = sys::run("sync", &[]);
    let _ = sys::run("mount", &["-o", "remount,ro", &at]);
    r
}

// --- drives

fn pick_disk(title: &str, not: &[&str]) -> Result<Option<disks::Disk>> {
    let mut list = disks::disks();
    list.retain(|d| !not.contains(&d.dev.as_str()));
    ensure!(
        !list.is_empty(),
        "no other drive was found. Plug it in and try again"
    );
    let items: Vec<(String, String)> = list
        .iter()
        .map(|d| {
            (
                format!("{} {}", d.model.trim(), size(d.size)),
                format!(
                    "{}{}, {}",
                    if d.usb { "USB, " } else { "" },
                    d.dev,
                    disks::holds(&d.dev)
                ),
            )
        })
        .collect();
    Ok(ui::menu(title, &items)?.map(|i| list.swap_remove(i)))
}

/// Everything on this drive goes away, so a glance at the wrong line must not be enough.
fn erase_ok(d: &disks::Disk) -> Result<bool> {
    let holds = disks::holds(&d.dev);
    let holds = if holds.is_empty() {
        "nothing we know"
    } else {
        &holds
    };
    ui::warn(&format!(
        "Everything on {} ({}, {}) will be DELETED. On it now: {holds}.",
        d.model.trim(),
        size(d.size),
        d.dev
    ));
    let b = [
        Button::new("Go back"),
        Button::risky("Delete everything on it"),
    ];
    if window::is_open() {
        return Ok(window::buttons("", &b, None)? == Some(1));
    }
    ui::confirm("Delete everything on it?")
}

/// What the drives themselves say about their condition.
pub fn health() -> Result<()> {
    need()?;
    let list = disks::disks();
    ensure!(!list.is_empty(), "no drive was found");
    for d in list {
        // Its exit code is a set of flags, so only the text counts.
        let o = Command::new("smartctl")
            .args(["-j", "-H", "-A", "-i", &d.dev])
            .output()
            .context("starting smartctl")?;
        let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap_or_default();
        let name = format!("{} ({}, {})", d.model.trim(), size(d.size), d.dev);
        let (bad, notes) = judge(&v);
        match bad {
            None => ui::warn(&format!("{name}: does not tell its condition")),
            Some(true) => ui::bad(&format!("{name}: FAILING. Copy your files off it now")),
            Some(false) if notes.iter().any(|n| n.1) => {
                ui::warn(&format!("{name}: works, but shows damage. Back it up"));
            }
            Some(false) => ui::good(&format!("{name}: healthy")),
        }
        for (n, _) in notes {
            say!("     {n}");
        }
    }
    Ok(())
}

/// Reads smartctl's answer: failing or not, and notes, the serious ones marked.
fn judge(v: &serde_json::Value) -> (Option<bool>, Vec<(String, bool)>) {
    let bad = v["smart_status"]["passed"].as_bool().map(|p| !p);
    let mut notes = Vec::new();
    for a in v["ata_smart_attributes"]["table"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let raw = a["raw"]["value"].as_u64().unwrap_or(0);
        let text = match a["id"].as_u64() {
            Some(5) => "damaged spots were replaced",
            Some(197) => "spots cannot be read right now",
            Some(198) => "spots are lost",
            _ => continue,
        };
        if raw > 0 {
            notes.push((format!("{raw} {text}"), true));
        }
    }
    let nvme = &v["nvme_smart_health_information_log"];
    if let Some(n) = nvme["percentage_used"].as_u64() {
        notes.push((format!("{n}% of its writing life is used"), n >= 90));
    }
    if let Some(n) = nvme["media_errors"].as_u64().filter(|n| *n > 0) {
        notes.push((format!("{n} read or write errors"), true));
    }
    if let Some(h) = v["power_on_time"]["hours"].as_u64() {
        notes.push((format!("ran for {h} hours ({} days)", h / 24), false));
    }
    if let Some(c) = v["temperature"]["current"].as_i64() {
        notes.push((format!("{} °F", c * 9 / 5 + 32), c >= 70));
    }
    (bad, notes)
}

/// Copies a whole drive, also a dying one: good parts first, bad spots at the end.
pub fn copy_drive() -> Result<()> {
    need()?;
    let Some(from) = pick_disk("Copy FROM (it is only read)", &[])? else {
        return Ok(());
    };
    let Some(to) = pick_disk("Copy TO (everything on it is deleted)", &[&from.dev])? else {
        return Ok(());
    };
    ensure!(
        to.size >= from.size,
        "the second drive is smaller: {} for {}",
        size(to.size),
        size(from.size)
    );
    if !erase_ok(&to)? {
        return Ok(());
    }
    let map = "/run/copy.map";
    let _ = fs::remove_file(map);
    let done = window::outside(|| -> Result<bool> {
        println!("Copying {} to {}. Ctrl+C stops.\n", from.dev, to.dev);
        let run = |more: &[&str]| {
            Command::new("ddrescue")
                .args(["-f"])
                .args(more)
                .args([&from.dev, &to.dev, map])
                .status()
        };
        // First everything that reads well, then three tries for the rest.
        Ok(run(&["-n"])?.success() && run(&["-d", "-r3"])?.success())
    })?;
    ensure!(
        done,
        "the copy was stopped. The second drive is not complete"
    );
    let bad = fs::read_to_string(map)?
        .lines()
        .filter(|l| !l.starts_with('#') && l.trim_end().ends_with('-'))
        .count();
    if bad == 0 {
        ui::good("Everything was copied.");
    } else {
        ui::warn(&format!("Copied, except {bad} unreadable places."));
    }
    ui::warn("Both drives now have the same ids. Unplug one of them before you start the PC.");
    Ok(())
}

pub fn deleted_files() -> Result<()> {
    need()?;
    say!("PhotoRec finds files by their content, so names are lost. TestDisk brings back");
    say!("lost partitions and files deleted a short time ago, with their names.");
    say!("Save what is found to ANOTHER drive, never to the one you search.");
    let b = ["PhotoRec", "TestDisk", "Go back"].map(Button::new);
    let program = match window::buttons("", &b, None)? {
        Some(0) => "photorec",
        Some(1) => "testdisk",
        _ => return Ok(()),
    };
    window::outside(|| Command::new(program).current_dir("/run").status())?;
    Ok(())
}

/// Turns another stick into an installer.
pub fn write_iso() -> Result<()> {
    let s = stick().context("the repair stick was not found")?;
    let list = isos(&s.at);
    ensure!(!list.is_empty(), "there are no ISO files on the stick");
    let items: Vec<(String, String)> = list
        .iter()
        .map(|p| {
            (
                p.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                size(fs::metadata(p).map_or(0, |m| m.len())),
            )
        })
        .collect();
    let Some(i) = ui::menu("Which ISO?", &items)? else {
        return Ok(());
    };
    let mut from = fs::File::open(&list[i])?;
    let mut first = [0u8; 512];
    from.read_exact(&mut first)?;
    ensure!(
        first[510..] == [0x55, 0xaa],
        "this ISO only starts from a kit stick, not when it is written to another one. Windows ISOs are like that. Restart and choose it in the stick's menu"
    );
    from.seek(SeekFrom::Start(0))?;
    let total = from.metadata()?.len();
    let Some(to) = pick_disk("Write it to", &[])? else {
        return Ok(());
    };
    ensure!(to.size >= total, "it does not fit on this drive");
    if !erase_ok(&to)? {
        return Ok(());
    }
    let mut out = fs::OpenOptions::new().write(true).open(&to.dev)?;
    let bar = ui::Progress::new("Writing", total);
    let mut buf = vec![0u8; 4 << 20];
    let mut since = 0;
    loop {
        let n = from.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        since += n;
        // Otherwise memory fills up and the bar is far ahead of the stick.
        if since >= 64 << 20 {
            out.sync_data()?;
            since = 0;
        }
        bar.add(n as u64);
    }
    out.sync_all()?;
    bar.finish();
    ui::good(&format!("{} is ready.", items[i].0));
    Ok(())
}

/// Turns another stick into a repair kit, with everything of this one except what is private.
pub fn make() -> Result<()> {
    need()?;
    let Some(to) = pick_disk("Which stick?", &[])? else {
        return Ok(());
    };
    ensure!(to.size > 3 << 30, "a stick with at least 4 GB is needed");
    if !erase_ok(&to)? {
        return Ok(());
    }
    make_on(&to.dev)
}

fn make_on(dev: &str) -> Result<()> {
    let own = stick().context("the repair stick was not found")?;
    let work = "/run/ventoy";
    sys::run("rm", &["-rf", work])?;
    sys::run("cp", &["-r", &format!("{TOOLS}/ventoy"), work])?;
    sys::run("chmod", &["-R", "u+w", work])?;
    say!("Preparing the stick...");
    sys::feed(
        "sh",
        &["-c", &format!("cd {work} && sh ./Ventoy2Disk.sh -I {dev}")],
        "y\ny\n",
    )
    .context("installing the start menu")?;
    let _ = sys::run("partprobe", &[dev]);
    let first = if dev.ends_with(|c: char| c.is_ascii_digit()) {
        format!("{dev}p1")
    } else {
        format!("{dev}1")
    };
    let mut n = 0;
    while info_kind(&first).as_deref() != Some("exfat") {
        ensure!(n < 40, "the new stick could not be read");
        n += 1;
        std::thread::sleep(Duration::from_millis(250));
    }
    let at = disks::open_any(Path::new(&first), "/run/new-stick", "exfat", 0)?;
    let mut list: Vec<PathBuf> = [
        "ventoy",
        "READ ME.txt",
        "Claude on Linux.sh",
        "Claude on Windows.exe",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    let ours = images(&own.at);
    ensure!(!ours.is_empty(), "our ISO is not on this stick");
    for (iso, ..) in ours {
        list.push(iso.strip_prefix(&own.at)?.to_owned());
    }
    for e in fs::read_dir(own.at.join(FOLDER))?.flatten() {
        // The login stays where it is.
        if !e.file_name().to_string_lossy().starts_with("private") {
            list.push(Path::new(FOLDER).join(e.file_name()));
        }
    }
    list.retain(|p| own.at.join(p).exists());
    let size_of = |p: &Path| {
        if p.is_dir() {
            crate::repair::weigh(p)
        } else {
            fs::metadata(p).map_or(0, |m| m.len())
        }
    };
    let total = list.iter().map(|p| size_of(&own.at.join(p))).sum();
    ensure!(
        crate::store::free_space(&at.0.0)? > total,
        "the new stick is too small: {} needed",
        ui::size(total)
    );
    let bar = ui::Progress::new("Copying", total);
    let mut failed = Vec::new();
    for p in &list {
        let (from, to) = (own.at.join(p), at.0.0.join(p));
        if let Some(d) = to.parent() {
            fs::create_dir_all(d)?;
        }
        if from.is_dir() {
            crate::repair::copy_all(&from, &to, &bar, &mut failed)?;
        } else {
            bar.add(fs::copy(&from, &to).with_context(|| format!("copying {}", p.display()))?);
        }
    }
    ensure!(failed.is_empty(), "not copied: {}", failed.join(", "));
    crate::store::sync(&at.0.0)?;
    bar.finish();
    ui::good("The new repair stick is ready.");
    Ok(())
}

fn info_kind(dev: &str) -> Option<String> {
    other::info(Path::new(dev)).map(|i| i.kind)
}

/// The stick's own files next to those of the PC.
pub fn files() -> Result<()> {
    need()?;
    writable(|at| {
        window::outside(|| Command::new("mc").arg(at).arg("/run").status())?;
        Ok(())
    })
}

// --- the AI helper

const ABOUT: &str = include_str!("kit-ai.md");

fn private_dir() -> Result<PathBuf> {
    // All of these are memory, never a disk of this PC.
    let base = ["/dev/shm", "/run"]
        .iter()
        .map(PathBuf::from)
        .chain(std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from))
        .find(|d| in_memory(d) && writes(d))
        .context("this PC has no folder that is kept in memory only")?;
    let dir = base.join(format!("revive-ai-{}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&dir)?;
    Ok(dir)
}

fn writes(d: &Path) -> bool {
    let t = d.join(format!(".revive-{}", std::process::id()));
    let ok = fs::write(&t, "").is_ok();
    let _ = fs::remove_file(t);
    ok
}

fn in_memory(d: &Path) -> bool {
    const TMPFS: i64 = 0x0102_1994;
    const RAMFS: i64 = 0x8584_58f6;
    let Ok(p) = std::ffi::CString::new(d.to_string_lossy().as_bytes()) else {
        return false;
    };
    // SAFETY: `p` is a valid C string and `s` is plain numbers.
    unsafe {
        let mut s: libc::statfs = std::mem::zeroed();
        libc::statfs(p.as_ptr(), &mut s) == 0 && [TMPFS, RAMFS].contains(&(s.f_type as i64))
    }
}

/// The unlocked folder. A process of its own removes it when this one ends, however it ends:
/// it waits for a pipe that only we hold open.
struct Wiped {
    dir: PathBuf,
    guard: std::process::Child,
}

impl Wiped {
    fn new(dir: PathBuf) -> Result<Self> {
        let mut c = Command::new("/proc/self/exe");
        c.args(["kit", "wipe"])
            .arg(&dir)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            // Not part of this terminal, so closing it does not end the guard first.
            .process_group(0);
        let guard = c.spawn().context("starting the guard")?;
        Ok(Self { dir, guard })
    }
}

impl Drop for Wiped {
    fn drop(&mut self) {
        drop(self.guard.stdin.take());
        let _ = self.guard.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The guard's side.
fn wipe(dir: &Path) -> Result<()> {
    ensure!(
        dir.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("revive-ai-")),
        "not a folder of the AI helper"
    );
    // SAFETY: this only ignores signals, so a closed terminal or Ctrl+C cannot stop it.
    unsafe {
        for s in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
            libc::signal(s, libc::SIG_IGN);
        }
    }
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
    // What is still ending may write a last file.
    for _ in 0..20 {
        let _ = fs::remove_dir_all(dir);
        std::thread::sleep(Duration::from_millis(100));
        if !dir.exists() {
            break;
        }
    }
    Ok(())
}

/// Asks for the password and unpacks the login, or makes a new one.
fn unlock(file: &Path, dir: &Path) -> Result<Option<Key>> {
    if !file.exists() {
        say!("Your login and conversations will be kept on this stick only, encrypted.");
        say!("Choose a password for them. Nobody can recover it, not even you.");
        let a = ui::password("New password")?;
        ensure!(a.chars().count() >= 8, "use at least 8 characters");
        ensure!(
            a == ui::password("The same again")?,
            "these are not the same"
        );
        return Ok(Some(Key::new(&a)?));
    }
    for _ in 0..3 {
        let p = ui::password("Password of this stick")?;
        if p.is_empty() {
            return Ok(None);
        }
        if let Some(k) = vault::open(&p, file, dir)? {
            return Ok(Some(k));
        }
        ui::warn("Wrong password.");
    }
    bail!("three wrong passwords")
}

/// Claude Code from the stick. Nothing of it stays on this PC.
pub fn ai() -> Result<()> {
    let rescue = crate::repair::in_rescue();
    let folder = if rescue {
        need()?;
        stick()
            .context("the repair stick was not found")?
            .at
            .join(FOLDER)
    } else {
        // Started from the stick on a PC that runs already.
        fs::canonicalize("/proc/self/exe")?
            .parent()
            .context("no folder")?
            .to_owned()
    };
    let program = folder.join("ai/claude-linux");
    ensure!(program.exists(), "this stick has no AI helper");
    if rescue {
        // The program expects the usual Linux loader.
        fs::create_dir_all("/lib64")?;
        let loader = "/lib64/ld-linux-x86-64.so.2";
        if fs::symlink_metadata(loader).is_err() {
            symlink(fs::read_link(Path::new(TOOLS).join("loader"))?, loader)?;
        }
        ensure!(
            crate::net::online(),
            "this needs the internet. Connect with Wi-Fi in the main menu, or plug in a cable"
        );
    }
    let file = folder.join("private.vault");
    let private = Wiped::new(private_dir()?)?;
    let dir = &private.dir;
    let Some(key) = unlock(&file, dir)? else {
        return Ok(());
    };
    fs::write(dir.join("CLAUDE.md"), ABOUT)?;
    let keep = |key: &Key| -> Result<()> {
        if rescue {
            writable(|_| vault::save(key, dir, &file))
        } else {
            vault::save(key, dir, &file)
        }
    };
    // Shows right away if the stick cannot be written.
    keep(&key)?;
    let over = Arc::new(AtomicBool::new(false));
    let status = std::thread::scope(|s| {
        let end = over.clone();
        let (key, keep) = (&key, &keep);
        s.spawn(move || {
            let mut n = 0;
            while !end.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                n += 1;
                // The PC may be turned off without a goodbye.
                if n % 480 == 0 {
                    let _ = keep(key);
                }
            }
        });
        let r = window::outside(|| start_ai(&program, dir, rescue));
        over.store(true, Ordering::Relaxed);
        r
    });
    let saved = keep(&key).context("your login could not be saved to the stick");
    // Before anything is printed: the terminal may be gone already.
    drop(private);
    saved?;
    let status = status?;
    if status.success() {
        ui::good("Saved to the stick. Nothing is left on this PC.");
    } else {
        ui::warn(&format!(
            "Claude Code ended with {status}. What it saved is on the stick."
        ));
    }
    Ok(())
}

fn start_ai(program: &Path, dir: &Path, rescue: bool) -> Result<std::process::ExitStatus> {
    let mut c = Command::new(program);
    c.env("CLAUDE_CONFIG_DIR", dir)
        .env("CLAUDE_CODE_TMPDIR", dir)
        .env("XDG_CACHE_HOME", dir.join("cache"))
        .env("XDG_STATE_HOME", dir.join("cache/state"))
        .env("DISABLE_AUTOUPDATER", "1")
        .env("DISABLE_INSTALLATION_CHECKS", "1");
    // A home of its own, in memory, so nothing it starts writes to the one of this PC.
    let home = dir.join("home");
    fs::create_dir_all(&home)?;
    if let Some(h) = std::env::var_os("HOME") {
        c.env("REVIVE_HOME", h);
    }
    c.env("HOME", home);
    if rescue {
        c.env("SSL_CERT_FILE", "/run/kit/ca-bundle.crt")
            .env("NODE_EXTRA_CA_CERTS", "/run/kit/ca-bundle.crt")
            .current_dir("/run");
    }
    // Closing the terminal must still leave time to save and wipe, so it only ends the child here.
    let stop: extern "C" fn(libc::c_int) = end_ai;
    // SAFETY: the handler only sets a flag. What runs between fork and exec is allowed there and
    // touches no memory.
    unsafe {
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        for s in [libc::SIGHUP, libc::SIGTERM] {
            libc::signal(s, stop as libc::sighandler_t);
        }
        c.pre_exec(|| {
            // Never without us, or nobody would wipe what it writes.
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            libc::signal(libc::SIGINT, libc::SIG_DFL);
            Ok(())
        });
    }
    let mut child = c.spawn().context("starting Claude Code")?;
    let mut since: Option<std::time::Instant> = None;
    loop {
        if let Some(s) = child.try_wait()? {
            return Ok(s);
        }
        if ENDING.load(Ordering::Relaxed) {
            match since {
                None => {
                    since = Some(std::time::Instant::now());
                    // SAFETY: a plain signal to our own child, which was not waited for yet.
                    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
                }
                Some(t) if t.elapsed() > Duration::from_secs(2) => child.kill()?,
                Some(_) => {}
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

static ENDING: AtomicBool = AtomicBool::new(false);

extern "C" fn end_ai(_: libc::c_int) {
    ENDING.store(true, Ordering::Relaxed);
}

pub fn main(args: &[String]) -> Result<()> {
    match args.first().map_or("", String::as_str) {
        "ai" => ai(),
        "health" => health(),
        "wipe" => wipe(Path::new(args.get(1).context("which folder?")?)),
        // For tests and scripts.
        "list" => {
            ensure!(sys::is_root(), "this needs administrator rights");
            if let Some(s) = stick() {
                println!("stick: {}, tools: {}", s.dev.display(), attach()?);
            }
            for o in other::scan() {
                println!("{}: {} ({})", o.dev.display(), o.name, o.fs);
            }
            Ok(())
        }
        "make" => {
            need()?;
            make_on(args.get(1).context("which stick?")?)
        }
        "fix" => {
            let dev = args.get(1).context("which partition?")?;
            let o = other::scan()
                .into_iter()
                .find(|o| o.dev == Path::new(dev))
                .with_context(|| format!("no system was found on {dev}"))?;
            other::fix(&o)
        }
        other => bail!("unknown command {other}. Known: ai, health, list, fix, make"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_condition() {
        let v = serde_json::json!({"smart_status": {"passed": true}, "temperature": {"current": 40},
            "ata_smart_attributes": {"table": [{"id": 5, "raw": {"value": 8}}, {"id": 197, "raw": {"value": 0}}]}});
        let (bad, notes) = judge(&v);
        assert_eq!(bad, Some(false));
        assert_eq!(notes[0], ("8 damaged spots were replaced".to_owned(), true));
        assert!(notes.contains(&("104 °F".to_owned(), false)));
        assert_eq!(judge(&serde_json::json!({})).0, None);
    }
}
