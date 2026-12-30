//! Turns a version's folder into the running system.

use crate::version::{System, relink};
use crate::{etc, store, sys};
use anyhow::{Context, Result, ensure};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

/// Programs that must run as root for everyone. Packages cannot carry that right,
/// so copies are made in memory at every start.
const ROOT_PROGRAMS: [&str; 14] = [
    "sudo",
    "su",
    "passwd",
    "unix_chkpwd",
    "mount",
    "umount",
    "newgrp",
    "sg",
    "newuidmap",
    "newgidmap",
    "chsh",
    "fusermount3",
    "pkexec",
    // Asks for the password in the desktop.
    "lib/polkit-1/polkit-agent-helper-1",
];

/// Usual places programs expect things, all leading into the current version.
fn usual_links(root: &Path) -> Result<()> {
    for d in [
        "usr",
        "lib",
        "usr/local/bin",
        "usr/local/share",
        "lib64",
        "tmp",
        "root",
        "home",
        "var",
        "etc",
        "opt",
        "mnt",
        "media",
        "boot",
    ] {
        fs::create_dir_all(root.join(d))?;
    }
    fs::set_permissions(root.join("tmp"), fs::Permissions::from_mode(0o1777))?;
    fs::set_permissions(root.join("root"), fs::Permissions::from_mode(0o700))?;
    for (link, to) in [
        ("usr/bin", "/run/current-system/sw/bin"),
        ("usr/sbin", "/run/current-system/sw/bin"),
        ("usr/share", "/run/current-system/sw/share"),
        ("lib/firmware", "/run/current-system/sw/lib/firmware"),
        ("bin", "usr/bin"),
        ("sbin", "usr/bin"),
        (
            "lib64/ld-linux-x86-64.so.2",
            "/run/current-system/glibc/lib/ld-linux-x86-64.so.2",
        ),
        ("var/run", "/run"),
    ] {
        let path = root.join(link);
        match fs::read_link(&path) {
            Ok(t) if t == Path::new(to) => {}
            Err(_) if fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) => {}
            _ => relink(Path::new(to), &path)?,
        }
    }
    // NetworkManager writes this file. A link to a service we do not run would stop it.
    let dns = root.join("etc/resolv.conf");
    if fs::read_link(&dns).is_ok_and(|t| t.to_string_lossy().contains("systemd/resolve")) {
        store::remove(&dns)?;
    }
    Ok(())
}

fn root_programs(sys: &System, number: u32) -> Result<()> {
    let dir = Path::new("/run/wrappers");
    sys::mount("tmpfs", dir, "tmpfs", libc::MS_NODEV, "mode=0755,size=64M")?;
    let bin = dir.join("bin");
    fs::create_dir_all(&bin)?;
    for name in ROOT_PROGRAMS {
        let sw = sys.dir(number).join("sw");
        let from = if name.contains('/') {
            sw.join(name)
        } else {
            sw.join("bin").join(name)
        };
        if let Some(real) = sys.real(&from) {
            let to = bin.join(name.rsplit('/').next().unwrap_or(name));
            fs::copy(&real, &to)?;
            fs::set_permissions(&to, fs::Permissions::from_mode(0o4555))?;
        } else if fs::symlink_metadata(&from).is_ok() {
            crate::ui::warn(&format!("{} leads nowhere", from.display()));
        }
    }
    Ok(())
}

/// Links the version's services and settings where systemd and udev look at runtime.
fn runtime_links(sys: &System, number: u32) -> Result<()> {
    let from = sys.dir(number).join("run");
    for (name, link) in [
        ("systemd/system", "/run/systemd/system"),
        ("systemd/user", "/run/systemd/user"),
        ("systemd/system.conf.d", "/run/systemd/system.conf.d"),
        ("tmpfiles.d", "/run/tmpfiles.d"),
        ("sysusers.d", "/run/sysusers.d"),
        ("sysctl.d", "/run/sysctl.d"),
        ("modules-load.d", "/run/modules-load.d"),
        ("udev/rules.d", "/run/udev/rules.d"),
    ] {
        let link = Path::new(link);
        if let Some(dir) = link.parent() {
            fs::create_dir_all(dir)?;
        }
        relink(&from.join(name), link)?;
    }
    let drivers = Path::new("/run/current-system/graphics");
    if drivers.exists() {
        relink(drivers, Path::new("/run/opengl-driver"))?;
    }
    Ok(())
}

pub const FISH: &str = "/run/current-system/sw/bin/fish";

/// A login shell can go away with its package. Nobody may be locked out by that.
fn login_shells(root: &Path) -> Result<()> {
    let path = root.join("etc/passwd");
    let old = fs::read_to_string(&path).context("reading /etc/passwd")?;
    let new = working_shells(&old, |s| Path::new(s).exists());
    if new != old {
        store::write_atomic(&path, new.as_bytes())?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))?;
    }
    Ok(())
}

fn working_shells(passwd: &str, there: impl Fn(&str) -> bool) -> String {
    passwd
        .lines()
        .map(|l| match l.rsplit_once(':') {
            Some((start, shell))
                if shell.starts_with("/run/current-system/sw/bin/") && !there(shell) =>
            {
                format!("{start}:/bin/bash\n")
            }
            _ => format!("{l}\n"),
        })
        .collect()
}

pub fn at_boot(number: u32) -> Result<()> {
    let sys = System::new("/");
    let dir = sys.dir(number);
    relink(&dir, Path::new("/run/current-system"))?;
    relink(&dir, Path::new("/run/booted-system"))?;
    // Each step on its own, so one failure does not skip the rest.
    let steps: [(&str, Result<()>); 10] = [
        ("vital files", crate::auto::heal(Path::new("/"))),
        ("machine id", machine_id(Path::new("/"))),
        ("usual folders", usual_links(Path::new("/"))),
        ("settings", etc::sync(Path::new("/")).map(|_| ())),
        ("services", runtime_links(&sys, number)),
        ("root programs", root_programs(&sys, number)),
        ("users", users(Path::new("/"))),
        ("login shells", login_shells(Path::new("/"))),
        ("kernel settings", kernel_settings()),
        ("hardware names", hardware_names()),
    ];
    if sys.current().map(|v| v.number).ok() != Some(number) {
        // An older system was started from the boot menu: make it the current one.
        sys.set_current(number)?;
    }
    let failed: Vec<String> = steps
        .into_iter()
        .filter_map(|(what, r)| r.err().map(|e| format!("{what}: {e:#}")))
        .collect();
    ensure!(failed.is_empty(), "{}", failed.join("; "));
    Ok(())
}

/// Without this id systemd takes the PC for one fresh from the factory and turns on
/// every service it knows.
fn machine_id(root: &Path) -> Result<()> {
    let path = root.join("etc/machine-id");
    let id = fs::read_to_string(&path).unwrap_or_default();
    if id.trim().len() == 32 && id.trim().chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(());
    }
    let new = fs::read_to_string("/proc/sys/kernel/random/uuid")?.replace('-', "");
    crate::store::remove(&path)?;
    crate::store::write_atomic(&path, new.as_bytes())?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o444))?;
    Ok(())
}

/// Device names and quirks for udev, compiled once for every new system.
fn hardware_names() -> Result<()> {
    let base = fs::read_link("/run/current-system/systemd")?;
    let mark = Path::new("/var/lib/revive/hwdb");
    let base = base.to_string_lossy();
    if Path::new("/etc/udev/hwdb.bin").exists() && fs::read_to_string(mark).is_ok_and(|m| m == base)
    {
        return Ok(());
    }
    sys::run("/run/current-system/systemd/bin/systemd-hwdb", &["update"])?;
    store::write_atomic(mark, base.as_bytes())
}

fn kernel_settings() -> Result<()> {
    fs::write(
        "/proc/sys/kernel/modprobe",
        "/run/current-system/sw/bin/modprobe",
    )?;
    fs::write(
        "/sys/module/firmware_class/parameters/path",
        "/nix/revive/firmware",
    )
    .context("setting the firmware folder")
}

/// Creates the system's own users and groups from the packages' lists.
pub fn users(root: &Path) -> Result<()> {
    for (name, mode, text) in [
        (
            "etc/passwd",
            0o644,
            "root:x:0:0:System administrator:/root:/bin/bash\n",
        ),
        ("etc/group", 0o644, "root:x:0:\n"),
        ("etc/shadow", 0o600, "root:!:1::::::\n"),
        ("etc/gshadow", 0o600, "root:!::\n"),
    ] {
        let path = root.join(name);
        if fs::metadata(&path).map_or(true, |m| m.len() == 0) {
            store::write_atomic(&path, text.as_bytes())?;
            fs::set_permissions(&path, fs::Permissions::from_mode(mode))?;
        }
    }
    sys::run("/run/current-system/systemd/bin/systemd-sysusers", &[])?;
    Ok(())
}

/// Prepares a freshly installed system from inside a chroot.
pub fn at_install(number: u32) -> Result<()> {
    let sys = System::new("/");
    relink(&sys.dir(number), Path::new("/run/current-system"))?;
    usual_links(Path::new("/"))?;
    etc::sync(Path::new("/"))?;
    runtime_links(&sys, number)?;
    users(Path::new("/"))?;
    hardware_names()
}

/// Switches the running system to another version with the same base.
pub fn live(number: u32) -> Result<()> {
    let sys = System::new("/");
    relink(&sys.dir(number), Path::new("/run/current-system"))?;
    runtime_links(&sys, number)?;
    login_shells(Path::new("/"))?;
    for f in etc::sync(Path::new("/"))? {
        crate::ui::warn(&format!(
            "/etc/{f} has your changes. The new default is in /etc/{f}.new"
        ));
    }
    if Path::new("/run/systemd/private").exists() {
        sys::run("systemctl", &["daemon-reload"])?;
    }
    Ok(())
}

/// Fails if an important service is not running, so the boot menu counts this start
/// as failed and goes back to the previous system after a few tries.
pub fn boot_ok() -> Result<()> {
    if let Ok(p) = fs::read_to_string("/run/revive-problem") {
        eprintln!("problem during start: {}", p.trim());
    }
    let bad = crate::auto::started()?;
    if bad.is_empty() {
        if crate::bios::on_trial()
            && let Err(e) = crate::bios::proven()
        {
            eprintln!("this system could not be marked as good: {e:#}");
        }
        fs::write("/run/revive-started", "")?;
        return Ok(());
    }
    let why = format!("not running: {}", bad.join(", "));
    // A new or just repaired system goes back at once. One that worked before stays up,
    // because it may still be useful, and says at the login screen what to do.
    if crate::boot::on_trial() || crate::auto::pending() {
        crate::auto::record_failure(&why);
        crate::boot::give_up();
    }
    anyhow::bail!(why)
}

/// Copies only the firmware this PC's devices ask for. Returns how many files.
pub fn pick_firmware(package: &Path, modules: &Path, to: &Path) -> Result<usize> {
    let mut m = crate::modules::Modules::open(modules)?;
    let mut names = std::collections::HashSet::new();
    for alias in crate::modules::present() {
        for d in m.for_alias(&alias) {
            names.extend(m.with_needs(&d));
        }
    }
    m.loaded.clear();
    let mut count = 0;
    for n in names {
        let Some(p) = m.path_of(&n) else { continue };
        for f in crate::modules::firmware_for(&n, &crate::modules::read_module(&p)?) {
            count += copy_firmware(&package.join("lib/firmware"), &f, to)?;
        }
    }
    Ok(count)
}

/// Intel Wi-Fi drivers name the newest file they could use. Often only an older one
/// exists, and the driver then looks for that.
fn older_intel(dir: &Path, file: &str) -> Option<String> {
    let split = |f: &str| -> Option<(String, u32)> {
        let (a, n) = f.strip_suffix(".ucode")?.rsplit_once('-')?;
        Some((a.to_owned(), n.parse().ok()?))
    };
    let (want, max) = split(file).filter(|(a, _)| a.starts_with("iwlwifi"))?;
    let best = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| split(&e.file_name().to_string_lossy()))
        .filter(|(a, n)| *a == want && *n <= max)
        .map(|(_, n)| n)
        .max()?;
    Some(format!("{want}-{best}.ucode"))
}

/// Copies one firmware file, or all that match when the driver gave a pattern.
/// Follows links by copying the link and what it points to.
pub fn copy_firmware(from: &Path, name: &str, to: &Path) -> Result<usize> {
    ensure!(
        !name.starts_with('/') && !name.contains(".."),
        "bad firmware name"
    );
    let (dir, file) = name.rsplit_once('/').unwrap_or(("", name));
    let older = older_intel(&from.join(dir), file);
    let file = older.as_deref().unwrap_or(file);
    let mut count = 0;
    for e in fs::read_dir(from.join(dir)).into_iter().flatten().flatten() {
        let have = e.file_name().to_string_lossy().into_owned();
        if !crate::modules::matches(file.as_bytes(), have.as_bytes()) || e.path().is_dir() {
            continue;
        }
        let dest = to.join(dir).join(&have);
        if fs::symlink_metadata(&dest).is_ok() {
            continue;
        }
        fs::create_dir_all(to.join(dir))?;
        if let Ok(target) = fs::read_link(e.path()) {
            symlink(&target, &dest)?;
            let real = fs::canonicalize(e.path())?;
            let top = fs::canonicalize(from)?;
            if let Ok(rel) = real.strip_prefix(&top) {
                count += copy_firmware(from, &rel.to_string_lossy(), to)?;
            }
        } else {
            fs::copy(e.path(), &dest)?;
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o644))?;
            count += 1;
        }
    }
    Ok(count)
}
