//! Repair: finds out why ReviveOS does not start, fixes that, restarts to test it, and
//! goes one step further if it was not enough. Nothing of the user's is ever deleted:
//! settings that get in the way are moved to /etc/revive/set-aside.

use crate::boot::{self, Boot};
use crate::disks::{self, Installed};
use crate::store::{self, Store, write_atomic};
use crate::ui::{self, size};
use crate::version::{System, Version, now, relink};
use crate::{etc, net, pkg, repair, say, setup, sys};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// Kept next to the versions, where both the system and the rescue system find them.
const STATE: &str = "nix/revive/repair.json";
const FAILED: &str = "nix/revive/failed-start";
const STARTS: &str = "nix/revive/starts";
const GOOD: &str = "nix/revive/good-etc";
const ASIDE: &str = "etc/revive/set-aside";
/// Small files the system cannot start or be used without.
const VITAL: [&str; 7] = [
    "passwd",
    "group",
    "shadow",
    "gshadow",
    "fstab",
    "hostname",
    "machine-id",
];
/// Parts that have to run for a start to count as good.
pub const NEEDED: [&str; 3] = [
    "dbus.service",
    "systemd-logind.service",
    "NetworkManager.service",
];

#[derive(Default, Serialize, Deserialize)]
struct State {
    /// The last step that was tried.
    step: u32,
    changes: Vec<String>,
}

fn roots() -> [&'static Path; 2] {
    [Path::new("/"), Path::new("/sysroot")]
}

/// True while a repair is being tested by starting the system.
pub fn pending() -> bool {
    roots().iter().any(|r| r.join(STATE).exists())
}

/// Leaves a note for the rescue system about what went wrong.
pub fn record_failure(why: &str) {
    let mut text = format!("{why}\n");
    if Path::new("/run/systemd/private").exists() {
        let journal = "/run/current-system/systemd/bin/journalctl";
        let _ = sys::run(journal, &["--sync"]);
        if let Ok(log) = sys::run(journal, &["-b", "--no-pager", "-o", "cat", "_PID=1"]) {
            text.extend(
                log.lines()
                    .filter(|l| telling(l))
                    .take(200)
                    .map(|l| format!("{l}\n")),
            );
        }
    }
    for r in roots() {
        if r.join("nix/revive/versions").is_dir() {
            let _ = write_atomic(&r.join(FAILED), text.as_bytes());
            return;
        }
    }
}

fn telling(line: &str) -> bool {
    ["Failed", "failed", "not found", "masked", "Timed out"]
        .iter()
        .any(|w| line.contains(w))
}

/// Counts starts that never finish, such as ones that hang. After three in a row the
/// rescue system takes over.
pub fn count_start(root: &Path) -> Result<bool> {
    let path = root.join(STARTS);
    let n = fs::read_to_string(&path)
        .ok()
        .and_then(|t| t.trim().parse::<u32>().ok())
        .unwrap_or(0)
        + 1;
    if n > 3 {
        store::remove(&path)?;
        return Ok(false);
    }
    write_atomic(&path, n.to_string().as_bytes())?;
    Ok(true)
}

/// Called once the system is up. Returns the parts that are not running.
pub fn started() -> Result<Vec<&'static str>> {
    let root = Path::new("/");
    store::remove(&root.join(STARTS))?;
    let down = |u: &&str| sys::run("systemctl", &["is-active", u]).is_err();
    let mut bad: Vec<&str> = NEEDED.into_iter().filter(down).collect();
    let mut note = String::new();
    // The PC runs, only a part of it does not: that needs no restart. A new system on trial
    // is not repaired, going back is safer.
    if !bad.is_empty() && !pending() && !crate::boot::on_trial() {
        let (done, still) = fix_running(&bad)?;
        bad = still;
        if bad.is_empty() && !done.is_empty() {
            note = report(root, &done)?;
        }
    }
    if bad.is_empty() {
        save_good(root)?;
        store::remove(&root.join(FAILED))?;
        if let Some(s) = read_state(root) {
            store::remove(&root.join(STATE))?;
            if !s.changes.is_empty() {
                note = report(root, &s.changes)?;
            }
        }
    } else if !pending() {
        note = format!(
            "Not running: {}. To fix it, log in and run: sudo revive repair\n",
            bad.join(", ")
        );
    }
    if !note.is_empty() {
        fs::create_dir_all("/run/issue.d")?;
        fs::write("/run/issue.d/revive.issue", format!("\n{note}\n"))?;
        let _ = sys::run("agetty", &["--reload"]);
    }
    Ok(bad)
}

/// Keeps what was repaired, for the login screen and the desktop.
fn report(root: &Path, changes: &[String]) -> Result<String> {
    let when = sys::run("date", &["+%B %-d, %-I:%M %p"]).unwrap_or_else(|_| pkg::date(now()));
    let note = format!(
        "Revive repaired this PC on {}:\n{}\n",
        when.trim(),
        list(changes)
    );
    write_atomic(
        &root.join("var/lib/revive/last-repair.txt"),
        note.as_bytes(),
    )?;
    Ok(note)
}

fn list(items: &[String]) -> String {
    items.iter().map(|c| format!("  - {c}\n")).collect()
}

fn read_state(root: &Path) -> Option<State> {
    serde_json::from_slice(&fs::read(root.join(STATE)).ok()?).ok()
}

/// Whether a vital file makes sense. Only its form is checked.
fn valid(name: &str, text: &str) -> bool {
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .collect();
    let table = |fields: usize| {
        lines.iter().all(|l| l.split(':').count() == fields)
            && lines.iter().any(|l| l.starts_with("root:"))
    };
    match name {
        "passwd" => {
            let person = |l: &&str| {
                l.split(':')
                    .nth(2)
                    .and_then(|u| u.parse().ok())
                    .is_some_and(|u: u32| (1000..60000).contains(&u))
            };
            table(7) && lines.iter().any(person)
        }
        "group" | "gshadow" => table(4),
        "shadow" => table(9),
        "fstab" => {
            let mut w = lines
                .iter()
                .map(|l| l.split_whitespace().collect::<Vec<_>>());
            w.any(|w| w.len() >= 4 && w[1] == "/" && w[0].starts_with("UUID=") && w[2] == "btrfs")
        }
        "machine-id" => text.trim().len() == 32,
        _ => !text.trim().is_empty() && !text.contains('\0'),
    }
}

fn read(path: &Path) -> String {
    fs::read(path)
        .map(|d| String::from_utf8_lossy(&d).into_owned())
        .unwrap_or_default()
}

/// Copies the vital files after every good start, outside of /etc.
fn save_good(root: &Path) -> Result<()> {
    let good = root.join(GOOD);
    fs::create_dir_all(&good)?;
    fs::set_permissions(&good, fs::Permissions::from_mode(0o700))?;
    for f in VITAL {
        let text = read(&root.join("etc").join(f));
        if valid(f, &text) && text != read(&good.join(f)) {
            write_atomic(&good.join(f), text.as_bytes())?;
            fs::set_permissions(good.join(f), fs::Permissions::from_mode(0o600))?;
        }
    }
    Ok(())
}

/// Moves something below / out of the way. Returns false if it was not there.
fn set_aside(root: &Path, path: &str) -> Result<bool> {
    let from = root.join(path);
    if fs::symlink_metadata(&from).is_err() {
        return Ok(false);
    }
    let mut n = 1;
    let to = loop {
        let to = root.join(ASIDE).join(n.to_string()).join(path);
        if fs::symlink_metadata(&to).is_err() {
            break to;
        }
        n += 1;
    };
    fs::create_dir_all(to.parent().context("no folder")?)?;
    fs::set_permissions(root.join(ASIDE), fs::Permissions::from_mode(0o700))?;
    fs::rename(&from, &to).with_context(|| format!("moving {}", from.display()))?;
    Ok(true)
}

/// Runs a program of the installed system, whether it is running or only mounted.
fn inside(root: &Path, program: &str, args: &[&str]) -> Result<String> {
    if root == Path::new("/") {
        return sys::run(program, args);
    }
    let r = root.to_string_lossy();
    let sw = format!("/run/current-system/sw/bin/{program}");
    let mut all = vec![&*r, &*sw];
    all.extend(args);
    sys::run("/bin/chroot", &all)
}

/// Makes extra drives optional and drops lines that mean nothing. A missing drive or a
/// typing mistake here is the most common reason for a Linux system not to start.
fn relax_fstab(text: &str) -> (String, Vec<String>) {
    const OWN: [&str; 4] = ["/", "/nix", "/home", "/boot"];
    let mut changes = Vec::new();
    let mut out = String::new();
    for l in text.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.is_empty() || w[0].starts_with('#') || (w.len() >= 4 && OWN.contains(&w[1])) {
            out += l;
        } else if w.len() < 4
            || w.len() > 6
            || !(w[1].starts_with('/') || w[1] == "none" || w[1] == "swap")
        {
            out += &format!("# Turned off by Revive, not understood: {l}");
            changes.push(format!(
                "turned off a line in /etc/fstab that makes no sense: {l}"
            ));
        } else if !w[3].split(',').any(|o| o == "nofail" || o == "noauto") {
            let rest: String = w[4..].iter().map(|x| format!(" {x}")).collect();
            out += &format!(
                "{} {} {} {},nofail,x-systemd.device-timeout=10s{rest}",
                w[0], w[1], w[2], w[3]
            );
            changes.push(format!(
                "starting no longer depends on the drive for {}",
                if w[1].starts_with('/') { w[1] } else { "swap" }
            ));
        } else {
            out += l;
        }
        out.push('\n');
    }
    (out, changes)
}

/// Puts back vital files that were emptied or cut off, for example by a crash. Runs at
/// every start, because without accounts nobody could log in to repair anything.
pub fn heal(root: &Path) -> Result<()> {
    for f in VITAL {
        let path = root.join("etc").join(f);
        let good = read(&root.join(GOOD).join(f));
        if !valid(f, &read(&path)) && valid(f, &good) {
            set_aside(root, &format!("etc/{f}"))?;
            write_atomic(&path, good.as_bytes())?;
            fs::set_permissions(&path, fs::Permissions::from_mode(mode_of(f)))?;
            eprintln!("Revive: /etc/{f} was damaged and is put back from a good copy.");
        }
    }
    Ok(())
}

fn mode_of(name: &str) -> u32 {
    match name {
        "shadow" | "gshadow" => 0o600,
        "machine-id" => 0o444,
        _ => 0o644,
    }
}

fn fix_vital_files(root: &Path, id: Option<(&str, &str)>, done: &mut Vec<String>) -> Result<()> {
    for f in VITAL {
        let path = root.join("etc").join(f);
        if valid(f, &read(&path)) {
            continue;
        }
        let good = read(&root.join(GOOD).join(f));
        let new = if valid(f, &good) {
            good
        } else if let ("fstab", Some((disk, boot))) = (f, id) {
            setup::fstab(disk, boot)
        } else {
            // The system creates these itself, so only accounts are really lost.
            if ["passwd", "shadow"].contains(&f) {
                ui::bad(&format!(
                    "/etc/{f} is damaged and there is no good copy of it."
                ));
            }
            continue;
        };
        set_aside(root, &format!("etc/{f}"))?;
        write_atomic(&path, new.as_bytes())?;
        fs::set_permissions(&path, fs::Permissions::from_mode(mode_of(f)))?;
        done.push(format!("/etc/{f} was damaged: put back a good copy"));
    }
    let path = root.join("etc/fstab");
    let (new, changes) = relax_fstab(&read(&path));
    if !changes.is_empty() {
        write_atomic(&path, new.as_bytes())?;
        done.extend(changes);
    }
    if inside(root, "visudo", &["-cqf", "/etc/sudoers"]).is_err() {
        for e in fs::read_dir(root.join("etc/sudoers.d"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let f = format!("etc/sudoers.d/{}", e.file_name().to_string_lossy());
            if inside(root, "visudo", &["-cqf", &format!("/{f}")]).is_err() {
                set_aside(root, &f)?;
                done.push(format!("set aside /{f}: it had a mistake that stops sudo"));
            }
        }
        if inside(root, "visudo", &["-cqf", "/etc/sudoers"]).is_err() {
            set_aside(root, "etc/sudoers")?;
            done.push("set aside /etc/sudoers: it had a mistake that stops sudo".into());
        }
    }
    Ok(())
}

/// Services named as failed in a log.
fn failed_units(log: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for l in log.lines() {
        let Some((unit, rest)) = l.split_once(": ") else {
            continue;
        };
        let known = [".service", ".socket", ".mount", ".target", ".timer"]
            .iter()
            .any(|e| unit.ends_with(e));
        if known
            && !unit.contains(' ')
            && rest.starts_with("Failed")
            && !out.iter().any(|u| u == unit)
        {
            out.push(unit.to_owned());
        }
    }
    out
}

/// The user's own settings that belong to a service.
fn settings_of(unit: &str) -> Vec<String> {
    let mut v = vec![
        format!("etc/systemd/system/{unit}"),
        format!("etc/systemd/system/{unit}.d"),
    ];
    if let Some((name, end)) = unit.split_once('@')
        && let Some((_, end)) = end.rsplit_once('.')
    {
        v.push(format!("etc/systemd/system/{name}@.{end}"));
        v.push(format!("etc/systemd/system/{name}@.{end}.d"));
    }
    let name = unit.split(['.', '@']).next().unwrap_or(unit);
    match name {
        "NetworkManager" => v.extend([
            "etc/NetworkManager/conf.d".into(),
            "etc/NetworkManager/NetworkManager.conf".into(),
        ]),
        "dbus" => v.extend(
            [
                "etc/dbus-1/system.conf",
                "etc/dbus-1/system.d",
                "etc/dbus-1/system-local.conf",
            ]
            .map(String::from),
        ),
        _ => {
            if let Some(n) = name.strip_prefix("systemd-") {
                v.push(format!("etc/systemd/{n}.conf"));
                v.push(format!("etc/systemd/{n}.conf.d"));
            }
        }
    }
    v
}

/// Sets the user's settings for one service aside. Untouched default files stay.
fn reset_unit(root: &Path, unit: &str, edited: &[String], done: &mut Vec<String>) -> Result<bool> {
    let mut found = false;
    for s in settings_of(unit) {
        let ours = etc::ships(s.trim_start_matches("etc/"));
        let changed = edited.iter().any(|e| s == format!("etc/{e}"));
        if (!ours || changed) && set_aside(root, &s)? {
            let what = if s.contains("systemd/system") {
                "its changed service file"
            } else {
                "its changed settings"
            };
            done.push(format!("{unit} did not start: set aside {what} /{s}"));
            found = true;
        }
    }
    Ok(found)
}

fn log_of(root: &Path) -> String {
    let mut log = read(&root.join(FAILED));
    if root != Path::new("/") {
        let r = root.to_string_lossy();
        let args = [
            &*r,
            "/run/current-system/systemd/bin/journalctl",
            "-D",
            "/var/log/journal",
            "-b",
            "0",
            "--no-pager",
            "-o",
            "cat",
        ];
        log += &sys::run("/bin/chroot", &args).unwrap_or_default();
    } else {
        log += &sys::run("journalctl", &["-b", "--no-pager", "-o", "cat"]).unwrap_or_default();
    }
    log
}

/// Signs of broken hardware, which no repair of the system can fix.
fn hardware(log: &str, root: &Path) -> Vec<&'static str> {
    let has = |words: &[&str]| words.iter().any(|w| log.contains(w));
    let mut v = Vec::new();
    if has(&[
        "critical medium error",
        "I/O error, dev sd",
        "I/O error, dev nvme",
        "failed command: READ",
        "UNC }",
    ]) || sys::run("btrfs", &["device", "stats", "-c", &root.to_string_lossy()]).is_err()
    {
        v.push("The disk reports errors and may be dying. Copy your files to another drive now (Get my files).");
    }
    if has(&["Machine check events logged", "Hardware Error"]) {
        v.push("The processor or memory reports hardware errors. Test the memory, and check for overheating.");
    }
    if log.matches("segfault at").count() > 20 {
        v.push(
            "Many programs crash at random. That often means bad memory: test it with memtest86+.",
        );
    }
    v
}

fn make_room(sys: &System, root: &Path, done: &mut Vec<String>) -> Result<()> {
    let free = |r: &Path| store::free_space(&r.join("nix"));
    if free(root)? > 1 << 30 {
        return Ok(());
    }
    let before = free(root)?;
    let _ = sys::run(
        "btrfs",
        &[
            "balance",
            "start",
            "-dusage=0",
            "-musage=0",
            &root.to_string_lossy(),
        ],
    );
    let mut st = Store::open(root)?;
    sys.clean(&mut st, &[])?;
    let _ = inside(
        root,
        "journalctl",
        &["-D", "/var/log/journal", "--vacuum-size=50M"],
    );
    store::sync(root)?;
    let after = free(root)?;
    done.push(format!(
        "the disk was full: freed {}",
        size(after.saturating_sub(before))
    ));
    if after < 500 << 20 {
        ui::warn(&format!(
            "The disk is still nearly full ({} free). Delete or move some of your own files.",
            size(after)
        ));
    }
    Ok(())
}

/// Downloads damaged packages again and rebuilds damaged version folders.
fn fix_packages(sys: &System, done: &mut Vec<String>) -> Result<()> {
    let mut st = Store::open(&sys.root)?;
    let versions = sys.list()?;
    let wanted = st.closure(versions.iter().flat_map(Version::paths));
    let broken = st.damaged(&wanted)?;
    if !broken.is_empty() {
        let names: Vec<&str> = broken.iter().map(|b| &b[33.min(b.len())..]).collect();
        ui::warn(&format!(
            "{} damaged packages: {}",
            broken.len(),
            names.iter().take(5).copied().collect::<Vec<_>>().join(", ")
        ));
        if repair::in_rescue() && !net::online() {
            net::use_saved(&sys.root);
        }
        if !net::online() {
            net::need_internet()?;
        }
        st.forget(&broken)?;
        let mut lost = Vec::new();
        for (b, name) in broken.iter().zip(&names) {
            match st.fetch(std::slice::from_ref(b)) {
                Ok(()) => done.push(format!("{name} was damaged: downloaded it again")),
                Err(e) => lost.push(format!("{name}: {e:#}")),
            }
        }
        if !lost.is_empty() {
            ui::bad(&format!("Could not repair:\n     {}", lost.join("\n     ")));
        }
    }
    for v in versions.iter().filter(|v| !sys.intact(v)) {
        sys.create(v, &std::env::current_exe()?)?;
        done.push(format!(
            "version {} of the system was damaged: rebuilt it",
            v.number
        ));
    }
    Ok(())
}

/// Step 1: look at everything and fix only what is wrong.
fn find_and_fix(
    sys: &System,
    id: Option<(&str, &str)>,
    enter: impl FnOnce() -> Result<Vec<sys::Mounted>>,
) -> Result<Vec<String>> {
    let root = sys.root.as_path();
    let mut done = Vec::new();
    say!("Checking free space...");
    make_room(sys, root, &mut done)?;
    say!("Checking packages...");
    fix_packages(sys, &mut done)?;
    // From here on, programs of the installed system itself are used.
    let _inner = enter()?;
    say!("Checking accounts, drives and settings...");
    fix_vital_files(root, id, &mut done)?;
    let edited = etc::sync(root)?;
    say!("Reading the log of the last start...");
    let log = log_of(root);
    for h in hardware(&log, root) {
        ui::warn(h);
    }
    let mut units = failed_units(&log);
    for u in NEEDED.iter().chain(&[
        "systemd-udevd.service",
        "systemd-journald.service",
        "getty@tty1.service",
        "getty.target",
        "multi-user.target",
    ]) {
        let link = root.join("etc/systemd/system").join(u);
        if fs::read_link(&link).is_ok_and(|t| t == Path::new("/dev/null")) {
            units.push((*u).to_owned());
        }
    }
    let target = "etc/systemd/system/default.target";
    if let Ok(t) = fs::read_link(root.join(target)) {
        let name = t
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if !["multi-user.target", "graphical.target"].contains(&&*name) && set_aside(root, target)?
        {
            done.push(format!(
                "the PC was set to start into {name}: back to the normal start"
            ));
        }
    }
    let mut unexplained = Vec::new();
    for u in units {
        if !reset_unit(root, &u, &edited, &mut done)? && NEEDED.contains(&&*u) {
            unexplained.push(u);
        }
    }
    if !unexplained.is_empty() {
        say!(
            "  Not started last time, cause unknown so far: {}",
            unexplained.join(", ")
        );
    }
    etc::sync(root)?;
    Ok(done)
}

/// Step 2: everything the user changed about how the system starts.
fn set_all_aside(root: &Path) -> Result<Vec<String>> {
    let edited = etc::sync(root)?;
    let mut done = Vec::new();
    let mut all: Vec<String> = [
        "systemd/system",
        "systemd/system.conf",
        "systemd/system.conf.d",
        "modules-load.d",
        "modprobe.d",
        "sysctl.d",
        "sysctl.conf",
        "udev/rules.d",
        "tmpfiles.d",
        "sysusers.d",
        "environment",
        "ld.so.preload",
        "ld.so.conf",
        "NetworkManager/conf.d",
        "dbus-1/system.d",
        "dbus-1/system-local.conf",
        "revive/kernel-options",
        "locale.conf",
        "vconsole.conf",
    ]
    .map(String::from)
    .to_vec();
    all.extend(
        edited
            .iter()
            .filter(|f| !["hosts", "revive/revive.conf"].contains(&f.as_str()))
            .cloned(),
    );
    for f in all {
        let path = root.join("etc").join(&f);
        let empty = fs::read_dir(&path).is_ok_and(|mut d| d.next().is_none())
            || fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == 0);
        // Files we ship that nobody edited are not the user's settings.
        let default = |n: &str| etc::ships(n) && !edited.iter().any(|e| e == n);
        let ours = match fs::read_dir(&path) {
            Ok(d) => d
                .flatten()
                .all(|e| default(&format!("{f}/{}", e.file_name().to_string_lossy()))),
            Err(_) => default(&f),
        };
        if !empty && !ours && set_aside(root, &format!("etc/{f}"))? {
            done.push(format!("set aside your own settings in /etc/{f}"));
        }
    }
    fs::create_dir_all(root.join("etc/systemd/system"))?;
    etc::sync(root)?;
    Ok(done)
}

/// Step 3: the version before the last change of the base system, else before the last change.
fn earlier(sys: &System) -> Result<Option<Version>> {
    let cur = sys.current()?;
    let mut old: Vec<Version> = sys
        .list()?
        .into_iter()
        .filter(|v| v.number < cur.number)
        .collect();
    old.sort_by_key(|v| (v.base != cur.base, v.number));
    Ok(old.pop())
}

/// Gets a disk that cannot be opened working again, from the mildest cure up.
fn revive_disk() -> Result<Vec<String>> {
    let mut done = Vec::new();
    for d in crate::init::block_devices().iter().filter(|d| is_ours(d)) {
        let dev = d.to_string_lossy();
        if crate::init::btrfs_id(d).is_none() {
            // Exits with 2 after a repair, so look at the disk and not at the exit code.
            let _ = sys::run("btrfs", &["rescue", "super-recover", "-y", &dev]);
            if crate::init::btrfs_id(d).is_some() {
                done.push(
                    "the start of the disk was damaged: put it back from its spare copy".into(),
                );
            }
        }
        if crate::init::btrfs_id(d).is_none() || disks::mount_system(d).is_ok() {
            continue;
        }
        if sys::Mounted::new(d, "/run/try", "btrfs", sys::RDONLY, "rescue=nologreplay").is_ok() {
            sys::run("btrfs", &["rescue", "zero-log", &dev])?;
            done.push("the disk's journal was damaged: cleared it. The last seconds before the crash may be lost".into());
        } else if sys::Mounted::new(d, "/run/try", "btrfs", 0, "rescue=usebackuproot").is_ok() {
            done.push("the disk's index was damaged: went back to its previous copy".into());
        }
    }
    Ok(done)
}

/// A partition the installer made for ReviveOS, readable or not.
fn is_ours(d: &Path) -> bool {
    let name = d
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    read(&Path::new("/sys/class/block").join(name).join("uevent"))
        .lines()
        .any(|l| l == "PARTNAME=ReviveOS")
}

/// Whether the rescue system was started because ReviveOS did not start.
pub fn needed() -> bool {
    // Drivers for disks are still loading when the menu appears.
    let begin = Instant::now();
    let ours = loop {
        let v: Vec<PathBuf> = crate::init::block_devices()
            .into_iter()
            .filter(|d| is_ours(d))
            .collect();
        let settled = !disks::disks().is_empty() && begin.elapsed() > Duration::from_secs(4);
        if !v.is_empty() || settled || begin.elapsed() > Duration::from_secs(12) {
            break v;
        }
        std::thread::sleep(Duration::from_millis(300));
    };
    if ours.is_empty() {
        return false;
    }
    match disks::systems().first() {
        Some(d) => disks::mount_system(d)
            .is_ok_and(|i| i.sys.root.join(STATE).exists() || i.sys.root.join(FAILED).exists()),
        // It is there but cannot be opened.
        None => true,
    }
}

pub fn main() -> Result<()> {
    if repair::in_rescue() {
        from_rescue(false)
    } else {
        live()
    }
}

/// `alone`: nobody asked for this, the PC came here by itself.
pub fn from_rescue(alone: bool) -> Result<()> {
    ui::title("Repair");
    let mut changes = Vec::new();
    if disks::systems().is_empty() {
        say!("ReviveOS cannot be opened. Looking at the disk itself...");
        changes = revive_disk()?;
        for c in &changes {
            ui::good(c);
        }
    }
    let mut i: Installed = repair::choose_system().context(
        "the disk with ReviveOS cannot be opened. If the PC does not list it at all, check its cable. Otherwise try Get my files",
    )?;
    let root = i.sys.root.clone();
    let mut state = read_state(&root).unwrap_or_default();
    let why = read(&root.join(FAILED));
    if let Some(l) = why.lines().next() {
        say!("Last start: {l}");
    }
    repair::repair_boot_partition(&mut i)?;
    let id = i.id.clone();
    let boot_id = i
        .boot_partition()
        .and_then(|p| disks::fat_id(&p))
        .or(i.boot_id.clone())
        .unwrap_or_default();
    if state.step == 0 {
        say!("\nStep 1 of 3: find the cause.");
        let found = find_and_fix(&i.sys, Some((&id, &boot_id)), || enter(&i))?;
        for c in &found {
            ui::good(c);
        }
        changes.extend(found);
        state.step = 1;
        if changes.is_empty() {
            say!("Nothing wrong was found.");
            if !alone && why.is_empty() {
                ui::good("Boot files are rebuilt to be sure.");
            }
        }
    }
    // Nothing found although it failed, or the last step was not enough: go further.
    let failed = !why.is_empty();
    if changes.is_empty() && state.step == 1 && failed {
        say!("\nStep 2 of 3: start without your own system settings.");
        let _inner = enter(&i)?;
        changes = set_all_aside(&root)?;
        for c in &changes {
            ui::good(c);
        }
        state.step = 2;
    }
    let boot = Boot {
        sys: &i.sys,
        esp: root.join("boot"),
        root_uuid: id,
    };
    if changes.is_empty() && state.step == 2 {
        say!("\nStep 3 of 3: go back to an earlier version of the system.");
        state.step = 3;
        if let Some(v) = earlier(&i.sys)? {
            pkg::undo_to(&i.sys, &v, Some(&boot))?;
            changes.push(format!("went back to version {} ({})", v.number, v.reason));
        }
    }
    if changes.is_empty() && state.step >= 3 {
        store::remove(&root.join(STATE))?;
        store::remove(&root.join(FAILED))?;
        bail!(
            "Revive tried everything it can do by itself. Your files are safe on the disk.\n     Next: Get my files, and then Install ReviveOS again"
        );
    }
    say!("\nRebuilding the boot files...");
    repair::rebuild_boot(&i.sys, &boot)?;
    state.changes.extend(changes);
    write_atomic(&root.join(STATE), &serde_json::to_vec_pretty(&state)?)?;
    store::remove(&root.join(FAILED))?;
    store::remove(&root.join(STARTS))?;
    store::sync(&root)?;
    boot::start_disk_next();
    drop(i);
    say!();
    if ui::countdown(
        "Restarting to see if it works. Revive comes back by itself if not.",
        10,
    )? {
        sys::reboot(false)?;
    }
    Ok(())
}

/// Makes the mounted system usable from inside.
pub fn enter(i: &Installed) -> Result<Vec<sys::Mounted>> {
    let at = |s: &str| i.sys.root.join(s);
    let mut v = vec![sys::Mounted::new(
        "tmpfs",
        at("run"),
        "tmpfs",
        0,
        "mode=0755",
    )?];
    let cur = i.sys.current()?;
    relink(
        &Path::new("/nix/revive/versions").join(cur.number.to_string()),
        &at("run/current-system"),
    )?;
    v.insert(0, sys::Mounted::new("/dev", at("dev"), "", sys::BIND, "")?);
    v.insert(0, sys::Mounted::new("proc", at("proc"), "proc", 0, "")?);
    v.insert(0, sys::Mounted::new("sysfs", at("sys"), "sysfs", 0, "")?);
    Ok(v)
}

/// Starts the needed parts that are down. Returns those that still do not run.
fn start_needed() -> Vec<&'static str> {
    let _ = sys::run("systemctl", &["daemon-reload"]);
    let _ = sys::run("systemctl", &["reset-failed"]);
    NEEDED
        .into_iter()
        .filter(|u| {
            sys::run("systemctl", &["is-active", u]).is_err()
                && sys::run("systemctl", &["restart", u]).is_err()
        })
        .collect()
}

/// Fixes the running system. The settings of what is down come first, because checking all
/// packages takes minutes on a slow drive. Returns what was done and what still does not run.
fn fix_running(down: &[&'static str]) -> Result<(Vec<String>, Vec<&'static str>)> {
    let root = Path::new("/");
    let mut done = Vec::new();
    let edited = etc::sync(root)?;
    for u in down {
        reset_unit(root, u, &edited, &mut done)?;
    }
    let bad = start_needed();
    if bad.is_empty() {
        return Ok((done, bad));
    }
    done.extend(find_and_fix(&System::new("/"), None, || Ok(Vec::new()))?);
    Ok((done, start_needed()))
}

/// Repairs the running system without a restart where that is possible.
fn live() -> Result<()> {
    if !sys::is_root() {
        let e = std::os::unix::process::CommandExt::exec(
            Command::new("sudo").args(["revive", "repair"]),
        );
        bail!("this needs administrator rights: {e}");
    }
    ui::title("Repair");
    let sys = System::new("/");
    let done = find_and_fix(&sys, None, || Ok(Vec::new()))?;
    let bad = start_needed();
    for c in &done {
        ui::good(c);
    }
    store::remove(Path::new("/run/issue.d/revive.issue"))?;
    if bad.is_empty() {
        ui::good(if done.is_empty() {
            "Nothing is wrong with the system itself."
        } else {
            "Repaired. Everything needed is running."
        });
        return Ok(());
    }
    ui::bad(&format!("Still not running: {}.", bad.join(", ")));
    if ui::confirm("Restart into Revive to go further? Save your work first")? {
        write_atomic(
            &sys.root.join(STATE),
            &serde_json::to_vec(&State {
                step: 1,
                changes: done,
            })?,
        )?;
        record_failure(&format!(
            "{} did not run at {}",
            bad.join(", "),
            pkg::date(now())
        ));
        repair::restart_rescue()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fstab_is_relaxed() {
        let own = setup::fstab("aa-bb", "1A2B-3C4D");
        assert!(valid("fstab", &own));
        assert_eq!(
            relax_fstab(&own),
            (own.clone(), vec![]),
            "our own lines stay as they are"
        );
        let (t, c) = relax_fstab(&format!(
            "{own}UUID=dead /mnt/games ext4 defaults 0 2\nUUID=x /ok ext4 nofail\ngarbage here\n"
        ));
        assert!(t.contains(
            "UUID=dead /mnt/games ext4 defaults,nofail,x-systemd.device-timeout=10s 0 2\n"
        ));
        assert!(
            t.contains("UUID=x /ok ext4 nofail\n") && t.contains("not understood: garbage here\n")
        );
        assert_eq!(c.len(), 2);
        assert!(!valid("fstab", "") && !valid("fstab", "UUID=x /mnt ext4 defaults 0 0"));
    }

    #[test]
    fn damaged_accounts_are_noticed() {
        let ok = "root:x:0:0::/root:/bin/bash\nsam:x:1000:1000::/home/sam:/bin/bash\n";
        assert!(valid("passwd", ok));
        for bad in ["", "root:x:0:0::/root:/bin/bash\n", &ok[..45], "\0\0\0\0"] {
            assert!(!valid("passwd", bad), "{bad:?}");
        }
        assert!(valid("shadow", "root:!:1::::::\n") && !valid("shadow", "root:!:1\n"));
    }

    #[test]
    fn log_names_failed_units() {
        let log = "a line\nNetworkManager.service: Failed with result 'exit-code'.\nFailed to start X.\nNetworkManager.service: Failed with result 'x'.\nfoo.service: Main process exited\nmnt-x.mount: Failed with result 'y'\n";
        assert_eq!(failed_units(log), ["NetworkManager.service", "mnt-x.mount"]);
        assert!(
            settings_of("getty@tty1.service")
                .contains(&"etc/systemd/system/getty@.service.d".to_owned())
        );
        assert!(
            settings_of("systemd-logind.service").contains(&"etc/systemd/logind.conf".to_owned())
        );
    }

    #[test]
    fn settings_are_moved_not_deleted() {
        let root = std::env::temp_dir().join(format!("revive-aside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for n in 1..=2 {
            fs::create_dir_all(root.join("etc")).unwrap();
            fs::write(root.join("etc/x"), n.to_string()).unwrap();
            assert!(set_aside(&root, "etc/x").unwrap());
        }
        assert!(!set_aside(&root, "etc/x").unwrap());
        assert_eq!(
            read(&root.join(ASIDE).join("1/etc/x")) + &read(&root.join(ASIDE).join("2/etc/x")),
            "12"
        );
        assert!(
            count_start(&{
                fs::create_dir_all(root.join("nix/revive")).unwrap();
                root.clone()
            })
            .unwrap()
        );
        assert!(count_start(&root).unwrap() && count_start(&root).unwrap());
        assert!(
            !count_start(&root).unwrap(),
            "the fourth unfinished start goes to the rescue system"
        );
        fs::remove_dir_all(&root).unwrap();
    }
}
