//! Repairs systems that are not ReviveOS: Windows and other Linux systems on this PC's drives.

use crate::sys::{self, Mounted};
use crate::ui::{self, size};
use crate::window::{self, Button};
use crate::{disks, kit, say, store};
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const AT: &str = "/run/other";
const ESP: &str = "/run/other-boot";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Windows,
    Linux,
    Mac,
}

#[derive(Clone, Debug)]
pub struct Found {
    pub dev: PathBuf,
    pub kind: Kind,
    pub name: String,
    pub fs: String,
    /// The part of a btrfs the system is in.
    sub: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Info {
    pub kind: String,
    pub label: String,
    pub uuid: String,
    pub part: String,
}

pub fn info(dev: &Path) -> Option<Info> {
    let text = sys::run("blkid", &["-o", "export", &dev.to_string_lossy()]).ok()?;
    let i = parse_info(&text);
    (!i.kind.is_empty()).then_some(i)
}

fn parse_info(text: &str) -> Info {
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
            .unwrap_or_default()
            .replace("\\ ", " ")
    };
    Info {
        kind: get("TYPE"),
        label: get("LABEL"),
        uuid: get("UUID"),
        part: get("PARTUUID"),
    }
}

/// The kernel's name for a filesystem.
pub fn driver(kind: &str) -> &str {
    if kind == "ntfs" { "ntfs3" } else { kind }
}

fn load_drivers() {
    for m in [
        "ntfs3", "exfat", "ext4", "xfs", "f2fs", "vfat", "btrfs", "hfsplus",
    ] {
        let _ = sys::run("modprobe", &[m]);
    }
}

fn os_name(text: &str) -> Option<(String, String)> {
    let get = |k: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(k))
            .map(|v| v.trim_matches(['"', '\'']).to_owned())
    };
    let id = get("ID=")?;
    Some((id.clone(), get("PRETTY_NAME=").unwrap_or(id)))
}

/// Every system on every drive, except ReviveOS, which repairs itself.
pub fn scan() -> Vec<Found> {
    load_drivers();
    let own = kit::stick().map(|s| s.dev);
    let mut out = Vec::new();
    let mut devs = crate::init::block_devices();
    // Drives unlocked before.
    devs.extend(
        fs::read_dir("/dev/mapper")
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| !p.ends_with("control")),
    );
    for dev in devs {
        if Some(&dev) == own.as_ref() {
            continue;
        }
        let Some(i) = info(&dev) else { continue };
        let found = |kind, name: &str, sub: &str| Found {
            dev: dev.clone(),
            kind,
            name: name.to_owned(),
            fs: i.kind.clone(),
            sub: sub.to_owned(),
        };
        match i.kind.as_str() {
            "ntfs" => {
                if let Ok(m) = disks::open_any(&dev, AT, "ntfs3", sys::RDONLY)
                    && m.0.0.join("Windows/System32/config").is_dir()
                {
                    out.push(found(Kind::Windows, "Windows", ""));
                }
            }
            "apfs" | "hfsplus" => out.push(found(Kind::Mac, "macOS", "")),
            "ext4" | "ext3" | "ext2" | "xfs" | "f2fs" | "btrfs" => {
                let btrfs = i.kind == "btrfs";
                // 5 is the top of every btrfs.
                let opts = if btrfs { "subvolid=5" } else { "" };
                let Ok(m) = Mounted::new(&dev, AT, driver(&i.kind), sys::RDONLY, opts) else {
                    continue;
                };
                let subs: &[&str] = if btrfs {
                    &["", "@", "root", "@root", "@rootfs"]
                } else {
                    &[""]
                };
                for sub in subs {
                    let root = m.0.join(sub);
                    let text = fs::read_to_string(root.join("etc/os-release"))
                        .or_else(|_| fs::read_to_string(root.join("usr/lib/os-release")));
                    if let Some((id, name)) = text.ok().as_deref().and_then(os_name) {
                        if id != "revive" {
                            out.push(found(Kind::Linux, &name, sub));
                        }
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Partitions with a password: LUKS on Linux, BitLocker on Windows.
fn locked() -> Vec<(PathBuf, &'static str)> {
    crate::init::block_devices()
        .into_iter()
        .filter_map(|d| {
            let kind = match info(&d)?.kind.as_str() {
                "crypto_LUKS" => "luks",
                "BitLocker" => "bitlk",
                _ => return None,
            };
            let name = d.file_name()?.to_string_lossy().into_owned();
            (!Path::new(&format!("/dev/mapper/open-{name}")).exists()).then_some((d, kind))
        })
        .collect()
}

fn unlock(dev: &Path, kind: &str) -> Result<()> {
    kit::need()?;
    let ask = if kind == "bitlk" {
        "BitLocker password or recovery key"
    } else {
        "Password of this drive"
    };
    let p = ui::password(ask)?;
    let name = format!(
        "open-{}",
        dev.file_name().unwrap_or_default().to_string_lossy()
    );
    let _ = sys::run("modprobe", &["dm-crypt"]);
    sys::feed(
        "cryptsetup",
        &[
            "open",
            "--type",
            kind,
            "--key-file",
            "-",
            &dev.to_string_lossy(),
            &name,
        ],
        &p,
    )
    .map_err(|_| anyhow::anyhow!("that did not open it. Is the password right?"))?;
    let _ = sys::run("vgchange", &["-ay"]);
    Ok(())
}

/// The page with all systems of this PC.
pub fn menu() -> Result<()> {
    let _ = kit::attach();
    loop {
        let (list, closed) = (scan(), locked());
        ensure!(
            !list.is_empty() || !closed.is_empty(),
            "no Windows, Linux or macOS was found on this PC's drives"
        );
        let line = |d: &Path| format!("{}, {}", d.display(), size(disks::size_of(d)));
        let mut items: Vec<(String, String)> = list
            .iter()
            .map(|f| (f.name.clone(), line(&f.dev)))
            .collect();
        items.extend(
            closed
                .iter()
                .map(|(d, _)| ("Locked drive".to_owned(), line(d))),
        );
        window::page(
            "Repair another system",
            "Windows, Linux and macOS on this PC",
        );
        let Some(i) = ui::menu("", &items)? else {
            return Ok(());
        };
        let r = match list.get(i) {
            Some(f) => one(f),
            None => {
                let (d, kind) = &closed[i - list.len()];
                unlock(d, kind)
            }
        };
        if let Err(e) = r {
            if e.is::<window::Cancelled>() {
                continue;
            }
            ui::bad(&format!("{e:#}"));
            window::buttons("", &[Button::new("Back")], None)?;
        }
    }
}

fn one(f: &Found) -> Result<()> {
    let mut items = vec![(
        "Find and fix".to_owned(),
        "boot files, disk errors, damaged settings".to_owned(),
    )];
    if f.kind == Kind::Mac {
        say!("Apple's own repair is on the Mac: hold Command+R while it starts.");
        say!("From here you can check the drive and copy files off it.");
        window::buttons("", &[Button::new("Back")], None)?;
        return Ok(());
    }
    items.push((
        "New password".into(),
        "for someone who is locked out".into(),
    ));
    if f.kind == Kind::Linux {
        items.push(("Terminal inside it".into(), String::new()));
    }
    loop {
        window::page(&f.name, &f.dev.display().to_string());
        let pick = ui::menu("", &items)?;
        window::page(&f.name, &f.dev.display().to_string());
        let r = match pick {
            None => return Ok(()),
            Some(0) => fix(f),
            Some(1) if f.kind == Kind::Windows => windows_password(f),
            Some(1) => linux_password(f),
            Some(_) => inside_terminal(f),
        };
        match r {
            Err(e) if e.is::<window::Cancelled>() => continue,
            Err(e) => ui::bad(&format!("{e:#}")),
            Ok(()) => {}
        }
        if window::has_news() {
            window::buttons("", &[Button::new("Back")], None)?;
        }
    }
}

pub fn fix(f: &Found) -> Result<()> {
    kit::need()?;
    let failed = match f.kind {
        Kind::Windows => windows(f)?,
        Kind::Linux => linux(f)?,
        Kind::Mac => bail!("macOS repairs itself: hold Command+R while the Mac starts"),
    };
    let _ = sys::run("sync", &[]);
    if failed == 0 {
        ui::good(&format!("Done. Restart and try {}.", f.name));
    } else {
        ui::warn(&format!(
            "{failed} things could not be repaired, see above."
        ));
    }
    Ok(())
}

/// Says how a step went and counts the failures.
fn step(name: &str, r: Result<String>) -> usize {
    match r {
        Ok(note) if note.is_empty() => ui::good(name),
        Ok(note) => ui::good(&format!("{name}: {note}")),
        Err(e) => {
            let text = format!("{e:#}");
            // Programs print a lot; the last line has the reason.
            let last = text
                .lines()
                .rfind(|l| !l.trim().is_empty())
                .unwrap_or("failed");
            ui::bad(&format!(
                "{name}: {}",
                last.chars().take(300).collect::<String>()
            ));
            return 1;
        }
    }
    0
}

/// Copies a file next to itself before it is replaced, once.
fn keep_old(p: &Path) -> Result<()> {
    let mut old = p.as_os_str().to_owned();
    old.push(".revive-old");
    if p.exists() && !Path::new(&old).exists() {
        fs::copy(p, old).with_context(|| format!("keeping a copy of {}", p.display()))?;
    }
    Ok(())
}

/// The boot partition of a drive: FAT with an EFI folder, best on the same drive.
fn boot_partition(near: &Path) -> Option<PathBuf> {
    let disk = disks::split_partition(near).ok().map(|d| d.0);
    let own = kit::stick().map(|s| s.dev);
    let own_disk = own
        .as_deref()
        .and_then(|d| disks::split_partition(d).ok())
        .map(|d| d.0);
    let mut all: Vec<(bool, PathBuf)> = crate::init::block_devices()
        .into_iter()
        .filter(|d| info(d).is_some_and(|i| i.kind == "vfat"))
        .filter_map(|d| {
            let on = disks::split_partition(&d).ok().map(|x| x.0);
            if on.is_some() && on == own_disk {
                return None;
            }
            let m = disks::open_any(&d, ESP, "vfat", sys::RDONLY).ok()?;
            m.0.0.join("EFI").is_dir().then_some((on != disk, d))
        })
        .collect();
    all.sort();
    all.into_iter().next().map(|(_, d)| d)
}

// --- Windows

const HIVES: [&str; 5] = ["SYSTEM", "SOFTWARE", "SAM", "SECURITY", "DEFAULT"];

/// A registry file starts with "regf" and is as long as it says.
fn hive_ok(p: &Path) -> bool {
    let Ok(f) = fs::File::open(p) else {
        return false;
    };
    let mut b = [0u8; 44];
    if f.read_exact_at(&mut b, 0).is_err() || &b[..4] != b"regf" {
        return false;
    }
    let says = u64::from(u32::from_le_bytes([b[40], b[41], b[42], b[43]]));
    f.metadata().is_ok_and(|m| m.len() >= says + 4096)
}

/// Hibernated Windows keeps changes only it knows about, so its drive must not be written.
fn hibernated(root: &Path) -> bool {
    let mut b = [0u8; 4];
    fs::File::open(root.join("hiberfil.sys"))
        .and_then(|f| f.read_exact_at(&mut b, 0))
        .is_ok_and(|()| b.eq_ignore_ascii_case(b"hibr") || b.eq_ignore_ascii_case(b"wake"))
}

fn windows(f: &Found) -> Result<usize> {
    let dev = f.dev.to_string_lossy().into_owned();
    {
        let look = disks::open_any(&f.dev, AT, "ntfs3", sys::RDONLY)?;
        ensure!(
            !hibernated(&look.0.0),
            "Windows is only asleep, and changing its drive now would lose data. Start it once and choose Shift + Shut down. If it cannot start, delete hiberfil.sys in a terminal; unsaved work from its last session is lost then"
        );
    }
    let mut failed = step(
        "File system",
        sys::run("ntfsfix", &[&dev]).map(|_| "Windows checks it again at the next start".into()),
    );
    // ntfsfix leaves the mark that makes Windows check the drive, which ntfs3 only opens by force.
    let root = Mounted::new(&f.dev, AT, "ntfs3", 0, "force")?;
    let config = root.0.join("Windows/System32/config");
    let broken: Vec<&str> = HIVES
        .into_iter()
        .filter(|h| !hive_ok(&config.join(h)))
        .collect();
    if broken.is_empty() {
        ui::good("Settings (registry): readable");
    } else {
        let back = config.join("RegBack");
        failed += step(
            &format!("Settings (registry): {} damaged", broken.join(", ")),
            if HIVES.iter().all(|h| hive_ok(&back.join(h))) {
                // All or none: they belong together.
                HIVES
                    .iter()
                    .try_for_each(|h| {
                        keep_old(&config.join(h))?;
                        fs::copy(back.join(h), config.join(h))?;
                        Ok(())
                    })
                    .map(|()| "put back from Windows' own copy".into())
            } else {
                Err(anyhow::anyhow!(
                    "Windows kept no copy. Start a Windows ISO from the stick and choose Repair, System Restore"
                ))
            },
        );
    }
    let free = store::free_space(&root.0)?;
    if free < 1 << 30 {
        ui::warn(&format!(
            "Only {} free. Windows needs a few GB to start and update",
            size(free)
        ));
    }
    failed += windows_boot(f, &root.0);
    Ok(failed)
}

fn windows_boot(f: &Found, root: &Path) -> usize {
    let Some(esp) = boot_partition(&f.dev) else {
        return step(
            "Boot files",
            Err(anyhow::anyhow!(
                "no boot partition was found. If this Windows starts the old way (BIOS), start a Windows ISO from the stick and choose Repair, Startup Repair"
            )),
        );
    };
    let r = (|| -> Result<String> {
        let _ = sys::run("fsck.vfat", &["-a", &esp.to_string_lossy()]);
        let m = disks::open_any(&esp, ESP, "vfat", 0)?;
        let ms = m.0.0.join("EFI/Microsoft/Boot");
        let source = root.join("Windows/Boot/EFI/bootmgfw.efi");
        let whole = |p: &Path| fs::read(p).is_ok_and(|b| b.len() > 100_000 && b.starts_with(b"MZ"));
        let loader = whole(&ms.join("bootmgfw.efi"));
        let store = hive_ok(&ms.join("BCD"));
        if loader && store {
            return Ok("in order".into());
        }
        ensure!(
            whole(&source),
            "Windows' own copy of its boot files is damaged too"
        );
        if !store {
            // The script would copy into an existing folder instead of over it.
            let old = ms.with_file_name("Boot.revive-old");
            let moved = ms.is_dir() && !old.exists();
            if moved {
                fs::rename(&ms, &old).context("setting the damaged boot files aside")?;
            } else if ms.is_dir() {
                fs::remove_dir_all(&ms)?;
            }
            // Copies the files and writes a new list of systems, as Windows' bcdboot does.
            let made = sys::run(
                "bcd-sys",
                &[
                    "-f",
                    "uefi",
                    "-s",
                    &m.0.0.to_string_lossy(),
                    &root.to_string_lossy(),
                ],
            );
            if made.is_err() && moved {
                let _ = fs::remove_dir_all(&ms);
                let _ = fs::rename(&old, &ms);
            }
            made.context("rebuilding Windows' boot files")?;
            ensure!(
                hive_ok(&ms.join("BCD")),
                "the new boot list is not complete"
            );
        }
        if !whole(&ms.join("bootmgfw.efi")) {
            fs::create_dir_all(&ms)?;
            fs::copy(&source, ms.join("bootmgfw.efi"))?;
        }
        Ok("rebuilt".into())
    })();
    let bad = step("Boot files", r);
    bad + step(
        "Start entry of this PC",
        start_entry(
            &esp,
            "Windows Boot Manager",
            "\\EFI\\Microsoft\\Boot\\bootmgfw.efi",
        ),
    )
}

/// Makes sure the firmware knows where a system starts.
fn start_entry(esp: &Path, name: &str, file: &str) -> Result<String> {
    if !Path::new("/sys/firmware/efi/efivars").exists() {
        return Ok("not needed, this PC starts the old way".into());
    }
    let id = info(esp).map(|i| i.part.to_lowercase()).unwrap_or_default();
    ensure!(!id.is_empty(), "the boot partition has no id");
    let list = sys::run("efibootmgr", &["-v"])?.to_lowercase();
    let tail = file.rsplit('\\').next().unwrap_or(file).to_lowercase();
    if list.lines().any(|l| l.contains(&id) && l.contains(&tail)) {
        return Ok("in order".into());
    }
    let (disk, number) = disks::split_partition(esp)?;
    sys::run(
        "efibootmgr",
        &[
            "-c",
            "-d",
            &disk,
            "-p",
            &number.to_string(),
            "-L",
            name,
            "-l",
            file,
        ],
    )?;
    Ok("made again".into())
}

/// The accounts in chntpw's list: (id, name, administrator).
fn parse_accounts(text: &str) -> Vec<(String, String, bool)> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('|').map(str::trim).collect();
            let [_, id, name, admin, ..] = c[..] else {
                return None;
            };
            (id.len() == 4 && id.chars().all(|c| c.is_ascii_hexdigit()))
                .then(|| (id.to_owned(), name.to_owned(), admin == "ADMIN"))
        })
        .collect()
}

fn windows_password(f: &Found) -> Result<()> {
    kit::need()?;
    {
        let look = disks::open_any(&f.dev, AT, "ntfs3", sys::RDONLY)?;
        ensure!(
            !hibernated(&look.0.0),
            "Windows is only asleep. Start it once and choose Shift + Shut down first"
        );
    }
    let root = Mounted::new(&f.dev, AT, "ntfs3", 0, "force")?;
    let sam = root.0.join("Windows/System32/config/SAM");
    let path = sam.to_string_lossy().into_owned();
    let list = Command::new("chntpw").args(["-l", &path]).output()?;
    let accounts = parse_accounts(&String::from_utf8_lossy(&list.stdout));
    ensure!(!accounts.is_empty(), "no accounts could be read");
    say!("This removes the password of a local account. For a Microsoft account, use");
    say!("account.live.com/password/reset instead.");
    let items: Vec<(String, String)> = accounts
        .iter()
        .map(|a| {
            (
                a.1.clone(),
                if a.2 { "administrator" } else { "" }.to_owned(),
            )
        })
        .collect();
    let Some(i) = ui::menu("Whose password?", &items)? else {
        return Ok(());
    };
    keep_old(&sam)?;
    // 1 removes the password, 2 unlocks the account, then quit and write.
    let mut child = Command::new("chntpw")
        .args(["-u", &format!("0x{}", accounts[i].0), &path])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    if let Some(mut s) = child.stdin.take() {
        use std::io::Write;
        s.write_all(b"1\nq\ny\n")?;
    }
    let text = String::from_utf8_lossy(&child.wait_with_output()?.stdout).into_owned();
    ensure!(
        text.to_lowercase().contains("password cleared") && hive_ok(&sam),
        "the password could not be removed"
    );
    ui::good(&format!(
        "{} now has no password. Set a new one in Windows right after logging in.",
        accounts[i].1
    ));
    Ok(())
}

// --- Linux

/// A Linux system opened with everything its own programs need.
struct Open {
    root: PathBuf,
    // Closed in this order, the innermost first.
    _inner: Vec<Mounted>,
    _root: Mounted,
}

impl Open {
    fn new(f: &Found) -> Result<Self> {
        crate::init::dev_links();
        let opts = match (f.fs.as_str(), f.sub.as_str()) {
            ("btrfs", "") => "subvolid=5".to_owned(),
            ("btrfs", s) => format!("subvol={s}"),
            _ => String::new(),
        };
        let root = Mounted::new(&f.dev, AT, driver(&f.fs), 0, &opts)
            .with_context(|| format!("opening {}", f.dev.display()))?;
        let at = root.0.clone();
        let mut inner = Vec::new();
        for (kind, dir) in [
            ("proc", "proc"),
            ("sysfs", "sys"),
            ("devtmpfs", "dev"),
            ("tmpfs", "run"),
        ] {
            inner.push(Mounted::new(kind, at.join(dir), kind, 0, "")?);
        }
        if Path::new("/sys/firmware/efi/efivars").exists() {
            let _ = Mounted::new(
                "efivarfs",
                at.join("sys/firmware/efi/efivars"),
                "efivarfs",
                0,
                "",
            )
            .map(|m| inner.push(m));
        }
        if let Ok(m) = Mounted::new("devpts", at.join("dev/pts"), "devpts", 0, "") {
            inner.push(m);
        }
        inner.reverse();
        Ok(Self {
            root: at,
            _inner: inner,
            _root: root,
        })
    }

    fn has(&self, program: &str) -> bool {
        ["usr/bin", "usr/sbin", "bin", "sbin", "usr/local/bin"]
            .iter()
            .any(|d| self.root.join(d).join(program).exists())
    }

    fn command(&self) -> Command {
        let mut c = Command::new("chroot");
        c.arg(&self.root)
            .args([
                "/usr/bin/env",
                "-i",
                "HOME=/root",
                "TERM=linux",
                "LANG=C.UTF-8",
            ])
            .arg("DEBIAN_FRONTEND=noninteractive")
            .arg("PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin");
        c
    }

    fn run(&self, line: &str) -> Result<String> {
        let o = self
            .command()
            .args(["sh", "-c", line])
            .stdin(std::process::Stdio::null())
            .output()?;
        if !o.status.success() {
            let text = [o.stdout, o.stderr].map(|b| String::from_utf8_lossy(&b).into_owned());
            bail!("{}\n{}", text[0].trim(), text[1].trim());
        }
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // Partitions its own `mount` opened, such as /boot.
        let _ = sys::run(
            "umount",
            &["-R", "-l", &self.root.join("boot").to_string_lossy()],
        );
        let _ = sys::run(
            "umount",
            &["-R", "-l", &self.root.join("efi").to_string_lossy()],
        );
    }
}

/// Turns off lines for drives that are gone, which otherwise stop the start for 90 seconds or
/// for good. Returns the new text and the places that were turned off.
fn heal_fstab(text: &str, there: &[Info]) -> (String, Vec<String>) {
    let mut gone = Vec::new();
    let mut out = String::new();
    for l in text.lines() {
        let words: Vec<&str> = l.split_whitespace().collect();
        let missing = !l.trim_start().starts_with('#')
            && words.len() >= 3
            && words[1] != "/"
            && words[0].split_once('=').is_some_and(|(k, v)| {
                let v = v.trim_matches('"');
                let same = |s: &str| s.eq_ignore_ascii_case(v);
                match k {
                    "UUID" => !there.iter().any(|i| same(&i.uuid)),
                    "PARTUUID" => !there.iter().any(|i| same(&i.part)),
                    "LABEL" => !there.iter().any(|i| i.label == v),
                    _ => false,
                }
            });
        if missing {
            gone.push(words[1].to_owned());
            out += "# Turned off by Revive, the drive is not there: ";
        }
        out += l;
        out.push('\n');
    }
    (out, gone)
}

fn check_files(f: &Found) -> Result<String> {
    let dev = f.dev.to_string_lossy().into_owned();
    let (program, args, fine): (&str, &[&str], i32) = match f.fs.as_str() {
        // 1: errors were repaired. 2: repaired, restart needed, which happens anyway.
        "ext4" | "ext3" | "ext2" => ("e2fsck", &["-f", "-y"], 2),
        "xfs" => ("xfs_repair", &[], 0),
        "f2fs" => ("fsck.f2fs", &["-a"], 1),
        _ => {
            // Btrfs repairs itself while in use; its own repair tool can do harm.
            let m = Mounted::new(&f.dev, AT, "btrfs", sys::RDONLY, "")?;
            let text = sys::run("btrfs", &["device", "stats", &m.0.to_string_lossy()])?;
            let bad = text.lines().any(|l| !l.ends_with(" 0"));
            ensure!(
                !bad,
                "the drive had read or write errors. Copy your files off it"
            );
            return Ok("in order".into());
        }
    };
    if f.fs == "xfs" {
        // Opening it once finishes what was being written at the crash.
        drop(Mounted::new(&f.dev, AT, "xfs", 0, ""));
    }
    let o = Command::new(program).args(args).arg(&dev).output()?;
    let code = o.status.code().unwrap_or(-1);
    ensure!(
        (0..=fine).contains(&code),
        "{}",
        String::from_utf8_lossy(&[o.stdout, o.stderr].concat())
    );
    Ok(if code == 0 {
        "in order"
    } else {
        "errors were repaired"
    }
    .into())
}

fn linux(f: &Found) -> Result<usize> {
    let mut failed = step("File system", check_files(f));
    let o = Open::new(f)?;
    let there: Vec<Info> = crate::init::block_devices()
        .iter()
        .filter_map(|d| info(d))
        .chain(info(&f.dev))
        .collect();
    let fstab = o.root.join("etc/fstab");
    let text = fs::read_to_string(&fstab).unwrap_or_default();
    let (new, gone) = heal_fstab(&text, &there);
    failed += step(
        "Drive list (fstab)",
        if gone.is_empty() {
            Ok("in order".into())
        } else {
            keep_old(&fstab)
                .and_then(|()| Ok(fs::write(&fstab, &new)?))
                .map(|()| format!("turned off missing drives: {}", gone.join(", ")))
        },
    );
    // Only what a start needs, shortest path first so that /boot comes before /boot/efi.
    let mut places: Vec<&str> = new
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter(|p| {
            ["/boot", "/efi", "/usr", "/var"]
                .iter()
                .any(|s| p.starts_with(s))
        })
        .collect();
    places.sort_by_key(|p| p.len());
    for p in &places {
        if let Err(e) = o.run(&format!("mount '{}'", p.replace('\'', ""))) {
            failed += step(&format!("Opening {p}"), Err(e));
        }
    }
    // Some systems find their boot partition by its type and do not list it.
    let hidden = if places
        .iter()
        .any(|p| o.root.join(&p[1..]).join("EFI").is_dir())
    {
        None
    } else {
        boot_partition(&f.dev)
    };
    if let Some(esp) = &hidden {
        // /boot itself only if the kernels are not on the main partition.
        let own = fs::read_dir(o.root.join("boot"))
            .into_iter()
            .flatten()
            .flatten()
            .next()
            .is_some();
        let at = if !own {
            "/boot"
        } else if o.root.join("efi").is_dir() {
            "/efi"
        } else {
            "/boot/efi"
        };
        fs::create_dir_all(o.root.join(&at[1..]))?;
        match o.run(&format!("mount -t vfat '{}' {at}", esp.display())) {
            Ok(_) => places.push(at),
            Err(e) => failed += step("Opening the boot partition", Err(e)),
        }
    }
    let free = store::free_space(&o.root)?;
    if free < 200 << 20 {
        ui::warn(&format!(
            "Only {} free. A full drive can stop the start by itself",
            size(free)
        ));
    }
    let lock = o.root.join("var/lib/pacman/db.lck");
    if lock.exists() {
        failed += step(
            "Interrupted update",
            fs::remove_file(&lock)
                .map(|()| "its lock was removed".into())
                .map_err(Into::into),
        );
    }
    if o.has("dpkg") {
        failed += step(
            "Interrupted installs",
            o.run("dpkg --configure -a").map(|_| String::new()),
        );
    }
    failed += step("Kernel", kernels(&o));
    failed += step("Start files (initramfs)", initramfs(&o));
    failed += step("Boot loader", loader(&o, f, &places));
    Ok(failed)
}

/// On Arch-like systems the kernel in /boot is a copy that an interrupted update can lose.
fn kernels(o: &Open) -> Result<String> {
    let mut back = Vec::new();
    for e in fs::read_dir(o.root.join("usr/lib/modules"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let Ok(name) = fs::read_to_string(e.path().join("pkgbase")) else {
            continue;
        };
        let (from, to) = (
            e.path().join("vmlinuz"),
            o.root.join(format!("boot/vmlinuz-{}", name.trim())),
        );
        if from.exists() && !to.metadata().is_ok_and(|m| m.len() > 0) {
            fs::copy(from, &to)?;
            back.push(name.trim().to_owned());
        }
    }
    let any = |d: &str| {
        fs::read_dir(o.root.join(d))
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                let n = e.file_name().to_string_lossy().into_owned();
                n.starts_with("vmlinuz") || n.starts_with("linux") || n.ends_with(".efi")
            })
    };
    ensure!(
        any("boot") || any("boot/EFI/Linux") || any("efi/EFI/Linux") || !back.is_empty(),
        "no kernel is installed. Choose Terminal inside it and install one"
    );
    Ok(if back.is_empty() {
        "there".into()
    } else {
        format!("put back {}", back.join(", "))
    })
}

/// `-u` alone does nothing for a start file that is gone, and old versions refuse `-c` for one
/// that exists.
const DEBIAN_INITRAMFS: &str = "set -e; for k in /boot/vmlinuz-*; do v=${k#/boot/vmlinuz-}; \
    [ -d /lib/modules/$v ] || continue; \
    update-initramfs -c -k $v || update-initramfs -u -k $v; done";

fn kernels_without_start_files(root: &Path) -> Vec<String> {
    // Unified files hold their own.
    if ["boot/EFI/Linux", "efi/EFI/Linux", "boot/efi/EFI/Linux"]
        .iter()
        .any(|d| fs::read_dir(root.join(d)).is_ok_and(|mut l| l.next().is_some()))
    {
        return Vec::new();
    }
    let boot = root.join("boot");
    let mut lost: Vec<String> = fs::read_dir(&boot)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_prefix("vmlinuz-")?.to_owned()))
        .filter(|v| {
            ![
                format!("initramfs-{v}.img"),
                format!("initrd.img-{v}"),
                format!("initrd-{v}"),
            ]
            .iter()
            .any(|n| boot.join(n).metadata().is_ok_and(|m| m.len() > 0))
        })
        .collect();
    lost.sort();
    lost
}

fn initramfs(o: &Open) -> Result<String> {
    for (program, line) in [
        ("limine-mkinitcpio", "limine-mkinitcpio"),
        ("mkinitcpio", "mkinitcpio -P"),
        ("update-initramfs", DEBIAN_INITRAMFS),
        ("dracut", "dracut --regenerate-all --force"),
    ] {
        if o.has(program) {
            // mkinitcpio also fails for a missing optional part, with working files.
            let note = match o.run(line) {
                Ok(_) => "rebuilt",
                Err(e) if format!("{e}").contains("Image generation successful") => {
                    "rebuilt, with warnings"
                }
                Err(e) => return Err(e),
            };
            // Some of them report success without having written anything.
            let lost = kernels_without_start_files(&o.root);
            ensure!(lost.is_empty(), "still missing for {}", lost.join(", "));
            return Ok(note.into());
        }
    }
    Ok("this system makes them another way".into())
}

fn loader(o: &Open, f: &Found, places: &[&str]) -> Result<String> {
    // Where the boot partition is, seen from inside.
    let esp = ["/efi", "/boot/efi", "/boot"]
        .into_iter()
        .find(|p| places.contains(p) && o.root.join(&p[1..]).join("EFI").is_dir());
    let efi = Path::new("/sys/firmware/efi").exists();
    let made = |ok: &str| Ok(ok.to_owned());
    let config = [
        "boot/limine.conf",
        "boot/limine/limine.conf",
        "boot/EFI/limine/limine.conf",
        "efi/limine.conf",
    ]
    .iter()
    .map(|p| o.root.join(p))
    .find(|p| p.exists());
    if let (Some(c), Some(esp)) = (&config, esp) {
        let source = o.root.join("usr/share/limine/BOOTX64.EFI");
        let base = o.root.join(&esp[1..]).join("EFI");
        let mut n = 0;
        for d in ["limine", "BOOT"] {
            for name in ["BOOTX64.EFI", "limine_x64.efi", "liminex64.efi"] {
                let to = base.join(d).join(name);
                if to.exists() && source.exists() {
                    keep_old(&to)?;
                    fs::copy(&source, &to)?;
                    n += 1;
                }
            }
        }
        if o.has("limine-update") {
            o.run("limine-update")?;
        }
        let text = fs::read_to_string(c).unwrap_or_default();
        ensure!(
            text.contains("protocol") || text.contains("PROTOCOL"),
            "Limine's settings in {} list no system. Choose Terminal inside it and run limine-update, or put back an older copy",
            c.strip_prefix(&o.root)?.display()
        );
        return made(&format!("Limine renewed ({n} files)"));
    }
    if let Some(esp) = esp
        && o.has("bootctl")
        && o.root.join(&esp[1..]).join("loader").is_dir()
    {
        o.run(&format!("bootctl --esp-path={esp} install"))?;
        return made("systemd-boot renewed");
    }
    let grub = ["grub", "grub2"]
        .into_iter()
        .find(|g| o.root.join("boot").join(g).is_dir());
    let Some(grub) = grub else {
        bail!("no boot loader we know was found (GRUB, Limine, systemd-boot)");
    };
    if let Some(esp) = esp.filter(|_| efi) {
        // Fedora and openSUSE sign theirs, so a home-made one must not replace it.
        if grub == "grub" && o.has("grub-install") {
            let id = fs::read_dir(o.root.join(&esp[1..]).join("EFI"))?
                .flatten()
                .find(|d| d.path().join("grubx64.efi").exists())
                .map(|d| d.file_name().to_string_lossy().into_owned());
            let id = id.map_or(String::new(), |i| {
                format!(" --bootloader-id='{}'", i.replace('\'', ""))
            });
            o.run(&format!(
                "grub-install --target=x86_64-efi --efi-directory={esp}{id}"
            ))?;
            // The file a PC starts when it has lost its own list of systems.
            if !o.root.join(&esp[1..]).join("EFI/BOOT/BOOTX64.EFI").exists() {
                o.run(&format!(
                    "grub-install --target=x86_64-efi --efi-directory={esp} --removable"
                ))?;
            }
        }
    } else if let Ok((disk, _)) = disks::split_partition(&f.dev) {
        o.run(&format!("{grub}-install --target=i386-pc {disk}"))?;
    }
    if o.has("update-grub") {
        o.run("update-grub")?;
    } else {
        o.run(&format!("{grub}-mkconfig -o /boot/{grub}/grub.cfg"))?;
    }
    made("GRUB renewed")
}

fn linux_password(f: &Found) -> Result<()> {
    let o = Open::new(f)?;
    let names: Vec<String> = fs::read_to_string(o.root.join("etc/passwd"))?
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split(':').collect();
            let id: u32 = c.get(2)?.parse().ok()?;
            (id == 0 || (1000..60000).contains(&id)).then(|| c[0].to_owned())
        })
        .collect();
    let items: Vec<(String, String)> = names.iter().map(|n| (n.clone(), String::new())).collect();
    let Some(i) = ui::menu("Whose password?", &items)? else {
        return Ok(());
    };
    let p = ui::password("New password")?;
    ensure!(!p.is_empty() && !p.contains('\n'), "the password is empty");
    ensure!(
        p == ui::password("The same again")?,
        "these are not the same"
    );
    let mut child = o
        .command()
        .arg("chpasswd")
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    if let Some(mut s) = child.stdin.take() {
        use std::io::Write;
        writeln!(s, "{}:{p}", names[i])?;
    }
    ensure!(child.wait()?.success(), "the password was not changed");
    ui::good(&format!("{} has a new password.", names[i]));
    Ok(())
}

fn inside_terminal(f: &Found) -> Result<()> {
    let o = Open::new(f)?;
    let shell = if o.has("bash") { "bash" } else { "sh" };
    window::outside(|| {
        println!("You are inside {} as root. Type exit to come back.", f.name);
        o.command().args([shell, "-l"]).status()
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kernels_need_their_start_files() {
        let root = std::env::temp_dir().join(format!("revive-start-files-{}", std::process::id()));
        let boot = root.join("boot");
        fs::create_dir_all(&boot).unwrap();
        for (n, text) in [
            ("vmlinuz-linux", "k"),
            ("initramfs-linux.img", "i"),
            ("vmlinuz-6.12", "k"),
            ("vmlinuz-6.13", "k"),
            ("initrd.img-6.13", ""),
        ] {
            fs::write(boot.join(n), text).unwrap();
        }
        assert_eq!(kernels_without_start_files(&root), ["6.12", "6.13"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_drives_are_turned_off() {
        let there = [Info {
            uuid: "AB-12".into(),
            ..Info::default()
        }];
        let text = "# list\nUUID=gone / ext4 defaults 0 1\nUUID=ab-12 /boot vfat defaults 0 2\nUUID=gone2 /games ext4 defaults 0 2\ntmpfs /tmp tmpfs\n";
        let (new, gone) = heal_fstab(text, &there);
        assert_eq!(gone, ["/games"]);
        assert!(new.contains("\nUUID=gone / ext4") && new.contains("\nUUID=ab-12"));
        assert!(new.contains("there: UUID=gone2 /games"));
        assert_eq!(heal_fstab(&new, &there).0, new);
    }

    #[test]
    fn windows_accounts() {
        let text = "| RID -|---------- Username ------------| Admin? |- Lock? --|\n| 01f4 | Administrator                  | ADMIN  | dis/lock |\n| 03e9 | Pat Lee                        |        |          |\n";
        let a = parse_accounts(text);
        assert_eq!(a.len(), 2);
        assert_eq!(a[1], ("03e9".into(), "Pat Lee".into(), false));
        assert!(a[0].2);
    }

    #[test]
    fn names() {
        let (id, name) = os_name("NAME=x\nID=cachyos\nPRETTY_NAME=\"CachyOS\"\n").unwrap();
        assert_eq!((id.as_str(), name.as_str()), ("cachyos", "CachyOS"));
        assert_eq!(
            parse_info("DEVNAME=/dev/sda4\nLABEL=My\\ Disk\nTYPE=ntfs\n").label,
            "My Disk"
        );
    }
}
