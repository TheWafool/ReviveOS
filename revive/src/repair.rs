//! The Revive tool: gets a broken system working again.

use crate::bios;
use crate::boot::{self, Boot};
use crate::disks::{self, Installed};
use crate::store::{self, Store};
use crate::ui::{self, size};
use crate::version::{System, Version};
use crate::{activate, etc, kit, net, other, pkg, say, setup, sys, window};
use anyhow::{Context, Result, bail, ensure};
use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn in_rescue() -> bool {
    Path::new(setup::CATALOG).exists()
}

type Action = fn() -> Result<()>;

struct Entry {
    name: &'static str,
    about: &'static str,
    action: Action,
}

const fn entry(name: &'static str, about: &'static str, action: Action) -> Entry {
    Entry {
        name,
        about,
        action,
    }
}

/// `auto`: this is the main screen of the rescue system, which repairs by itself if the PC
/// came here because it could not start.
pub fn menu(auto: bool) -> Result<()> {
    let rescue = in_rescue();
    if !rescue && !sys::is_root() {
        let e = Command::new("sudo").arg("revive").exec();
        bail!("this needs administrator rights: {e}");
    }
    // Looks at the disks while the logo still moves.
    let broken = auto && crate::auto::needed();
    crate::splash::stop(true);
    let _window = window::open();
    if broken {
        window::page(
            "Repair",
            "ReviveOS did not start, so Revive is here to repair it.",
        );
        if ui::countdown("The repair starts by itself.", 10)?
            && let Err(e) = crate::auto::from_rescue(true)
        {
            ui::bad(&format!("{e:#}"));
            back()?;
        }
    }
    let mut items = vec![entry("Repair this PC", "", crate::auto::main)];
    if rescue {
        items.push(entry("Install ReviveOS", "", || setup::main(&[])));
        items.push(entry(
            "Repair another system",
            "Windows, Linux",
            other::menu,
        ));
        items.push(entry("Get my files", "to another drive", rescue_files));
        items.push(entry(
            "Drives and files",
            "health, copy, deleted files, USB sticks",
            drives,
        ));
        items.push(entry(
            "AI helper",
            "Claude Code, with your own account",
            kit::ai,
        ));
    }
    items.push(entry("Wi-Fi", "", net::wifi));
    items.push(entry(
        "More tools",
        "undo, check, boot files, terminal",
        more,
    ));
    items.push(entry("Restart or shut down", "", power));
    let title = "Revive";
    while choose(
        title,
        concat!("ReviveOS ", env!("CARGO_PKG_VERSION")),
        &items,
    )? || rescue
    {}
    Ok(())
}

/// Shows a menu and runs what is chosen. Returns false if the user went back.
fn choose(title: &str, about: &str, items: &[Entry]) -> Result<bool> {
    if !window::page(title, about) {
        say!("\n{title}   {about}\n");
    }
    let shown: Vec<(String, String)> = items
        .iter()
        .map(|i| (i.name.into(), i.about.into()))
        .collect();
    let Some(i) = ui::menu("", &shown)? else {
        return Ok(false);
    };
    window::page(items[i].name, items[i].about);
    match (items[i].action)() {
        Ok(()) => {}
        Err(e) if e.is::<window::Cancelled>() => return Ok(true),
        Err(e) => ui::bad(&format!("{e:#}")),
    }
    // Nothing to read, nothing to wait for.
    if window::has_news() {
        back()?;
    }
    Ok(true)
}

fn back() -> Result<()> {
    if window::is_open() {
        window::buttons("", &[window::Button::new("Back")], None)?;
    }
    Ok(())
}

fn drives() -> Result<()> {
    let items = [
        entry(
            "Health",
            "what the drives say about themselves",
            kit::health,
        ),
        entry("Copy a whole drive", "also a dying one", kit::copy_drive),
        entry(
            "Deleted files",
            "find files and partitions again",
            kit::deleted_files,
        ),
        entry(
            "Write an ISO",
            "make another USB stick start",
            kit::write_iso,
        ),
        entry(
            "Make another repair stick",
            "a copy of this one, without your login",
            kit::make,
        ),
        entry("Files on the stick", "", kit::files),
    ];
    while choose("Drives and files", "", &items)? {}
    window::page("", "");
    Ok(())
}

fn more() -> Result<()> {
    let mut items = vec![
        entry("Undo", "back to an earlier version of the system", undo),
        entry("Check", "packages, settings and disk errors", check),
        entry("Fix boot", "rebuild the boot files", fix_boot),
        entry("Terminal", "", terminal),
    ];
    if !in_rescue() {
        items.push(entry("Restart into Revive", "", restart_rescue));
    }
    while choose("More tools", "", &items)? {}
    window::page("", "");
    Ok(())
}

fn power() -> Result<()> {
    let b = ["Restart", "Shut down"].map(window::Button::new);
    if window::is_open() {
        return match window::buttons("", &b, None)? {
            Some(0) => leave(false),
            Some(_) => leave(true),
            None => Ok(()),
        };
    }
    leave(ui::confirm("Shut down instead of restarting?")?)
}

fn leave(off: bool) -> Result<()> {
    window::page(if off { "Shutting down" } else { "Restarting" }, "");
    if !in_rescue() {
        let what = if off { "poweroff" } else { "reboot" };
        sys::run("systemctl", &[what])?;
        return Ok(());
    }
    sys::reboot(off)
}

pub fn terminal() -> Result<()> {
    window::outside(|| {
        println!("Type exit to come back.");
        Command::new("bash").arg("-l").status()
    })?;
    Ok(())
}

pub fn restart_rescue() -> Result<()> {
    boot::next_start(boot::RESCUE)?;
    if Path::new("/run/systemd/private").exists() {
        sys::run("systemctl", &["reboot"])?;
        return Ok(());
    }
    sys::reboot(false)
}

/// Finds the installed system, asking only when there is more than one.
pub fn choose_system() -> Result<Installed> {
    let found = disks::systems();
    let dev = match found.len() {
        0 => bail!("no ReviveOS was found on any disk"),
        1 => &found[0],
        _ => {
            let items: Vec<(String, String)> = found
                .iter()
                .map(|d| (d.to_string_lossy().into_owned(), size(disks::size_of(d))))
                .collect();
            &found[ui::menu("Which ReviveOS?", &items)?.context("nothing was chosen")?]
        }
    };
    disks::mount_system(dev)
}

/// Runs a job on the installed system, whether it is running or on a disk.
fn with_system(need_boot: bool, job: impl Fn(&System, Option<&Boot>) -> Result<()>) -> Result<()> {
    if !in_rescue() {
        let sys = System::new("/");
        let boot = if need_boot {
            Some(pkg::boot_for(&sys)?)
        } else {
            None
        };
        return job(&sys, boot.as_ref());
    }
    let mut i = choose_system()?;
    say!("Found ReviveOS on {}.", i.dev.display());
    if need_boot {
        repair_boot_partition(&mut i)?;
    }
    let boot = need_boot.then(|| Boot {
        sys: &i.sys,
        esp: i.sys.root.join("boot"),
        root_uuid: i.id.clone(),
    });
    job(&i.sys, boot.as_ref())
}

/// Checks the boot partition, repairs it, or makes a new filesystem on it.
pub fn repair_boot_partition(i: &mut Installed) -> Result<()> {
    if let Some(p) = i.boot_partition() {
        let p = p.to_string_lossy().into_owned();
        // 0: clean, 1: errors were fixed. Anything else means it could not be fixed.
        let code = Command::new("fsck.fat")
            .args(["-a", "-w", &p])
            .output()?
            .status
            .code();
        if matches!(code, Some(0 | 1)) && i.mount_boot().is_ok() {
            if code == Some(1) {
                ui::good("Fixed errors on the boot partition.");
            }
            return Ok(());
        }
    }
    ui::warn("The boot partition cannot be read.");
    let (disk, number) = disks::split_partition(&i.dev)?;
    let j: serde_json::Value = serde_json::from_str(&sys::run("sfdisk", &["--json", &disk])?)?;
    let parts = j["partitiontable"]["partitions"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let end = |p: &serde_json::Value| Some(p["start"].as_u64()? + p["size"].as_u64()?);
    let system = parts
        .iter()
        .find(|p| p["node"].as_str().map(Path::new) == Some(&i.dev))
        .and_then(|p| p["start"].as_u64());
    let ends_at_system = |p: &serde_json::Value| system.is_some() && end(p) == system;
    let node = parts
        .iter()
        .find(|p| p["name"] == "ReviveOS boot")
        // Old partition tables have no names: it is the one right before the system.
        .or_else(|| parts.iter().find(|p| p["type"] == "c" && ends_at_system(p)))
        .and_then(|p| p["node"].as_str())
        .with_context(|| format!("the boot partition next to {disk} partition {number} is gone"))?;
    ensure!(
        ui::confirm(&format!(
            "Make {node} new? It only holds boot files, which are rebuilt next."
        ))?,
        "the boot partition was left as it is"
    );
    let id = i.boot_id.clone().unwrap_or_default().replace('-', "");
    let mut args = vec!["-F", "32", "-n", "REVIVE"];
    if id.len() == 8 {
        args.extend(["-i", &id]);
    }
    args.push(node);
    sys::run("mkfs.fat", &args)?;
    i.mount_boot()?;
    Ok(())
}

pub fn fix_boot() -> Result<()> {
    ui::title("Fix boot");
    with_system(true, |sys, boot| {
        let boot = boot.context("no boot partition")?;
        rebuild_boot(sys, boot)?;
        ui::good("Done. Restart to try it.");
        Ok(())
    })
}

/// Writes everything the PC needs to start, from the packages on the disk.
pub fn rebuild_boot(sys: &System, boot: &Boot) -> Result<()> {
    let cur = sys.current()?;
    let menu = boot_file(sys, &cur, "systemd-bootx64.efi")?;
    boot.install_menu(&menu)?;
    ui::good("Boot menu installed.");
    // The newest version of every system that can still be started.
    let mut done = HashSet::new();
    let mut first_error = None;
    for v in std::iter::once(cur.clone()).chain(sys.list()?.into_iter().rev()) {
        if done.len() == 2 || !done.insert(v.system) {
            continue;
        }
        match boot.write(&v, true) {
            Ok(()) => ui::good(&format!("Boot file for system {} rebuilt.", v.system)),
            Err(e) => {
                ui::bad(&format!("System {}: {e:#}", v.system));
                first_error.get_or_insert(e);
            }
        }
    }
    if in_rescue() {
        match disks::rescue_image().and_then(|i| boot.install_rescue(&i)) {
            Ok(()) => ui::good("Revive is on the disk."),
            // Started from this disk, so it is there and works.
            Err(_) if boot.esp.join("EFI/Linux").join(boot::RESCUE).exists() => {
                ui::good("Revive is on the disk.")
            }
            Err(e) => ui::warn(&format!("Revive was not copied to the disk: {e:#}")),
        }
        if let Some(p) = mounted_device(&boot.esp)
            && let Ok((disk, n)) = disks::split_partition(&p)
        {
            if bios::mode() {
                bios::install(&disk, &boot.esp, true)?;
                ui::good("The start program is on the disk.");
            } else {
                match boot::register(&disk, n) {
                    Ok(()) => ui::good("The PC's own boot list is right."),
                    Err(e) => ui::warn(&format!("The PC's own boot list was not changed: {e:#}")),
                }
            }
        }
    }
    if let Some(e) = first_error {
        return Err(e.context("some boot files could not be rebuilt. Run Check, then try again"));
    }
    Ok(())
}

fn mounted_device(at: &Path) -> Option<PathBuf> {
    let at = at.to_string_lossy();
    fs::read_to_string("/proc/mounts")
        .ok()?
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let dev = w.next()?;
            (w.next()? == at && dev.starts_with("/dev/")).then(|| dev.into())
        })
        .next_back()
}

/// Boot programs come from the system, or from the rescue image if damaged there.
fn boot_file(sys: &System, v: &Version, name: &str) -> Result<Vec<u8>> {
    let own = sys
        .root
        .join(v.base.systemd.trim_start_matches('/'))
        .join("lib/systemd/boot/efi")
        .join(name);
    fs::read(own)
        .or_else(|_| fs::read(Path::new("/revive").join(name)))
        .with_context(|| format!("{name} is missing"))
}

pub fn undo() -> Result<()> {
    ui::title("Undo");
    with_system(true, |sys, boot| {
        let cur = sys.current()?;
        let mut all = sys.list()?;
        all.retain(|v| v.number != cur.number);
        all.reverse();
        ensure!(!all.is_empty(), "there is no earlier version to go back to");
        say!("Now: version {} ({})\n", cur.number, cur.reason);
        let items: Vec<(String, String)> = all
            .iter()
            .map(|v| {
                (
                    format!("Version {}", v.number),
                    format!("{} UTC  {}", pkg::date(v.created), v.reason),
                )
            })
            .collect();
        let Some(i) = ui::menu("Go back to", &items)? else {
            return Ok(());
        };
        pkg::undo_to(sys, &all[i], if in_rescue() { boot } else { None })?;
        ui::good("Done. Your own files were not touched.");
        Ok(())
    })
}

pub fn check() -> Result<()> {
    ui::title("Check");
    with_system(false, |sys, _| {
        let root = &sys.root;
        let free = store::free_space(&root.join("nix"))?;
        if free < 2 << 30 {
            ui::warn(&format!(
                "The disk is almost full: {} free. `pkg clean` can help.",
                size(free)
            ));
        } else {
            ui::good(&format!("Disk space: {} free.", size(free)));
        }
        let errors = sys::run("btrfs", &["device", "stats", "-c", &root.to_string_lossy()]);
        match errors {
            Ok(_) => ui::good("The disk has reported no errors."),
            Err(e) => ui::warn(&format!(
                "The disk has reported errors. Copy your files soon.\n{e:#}"
            )),
        }
        for v in fs::read_dir(root.join("nix/revive/versions"))? {
            let name = v?.file_name().to_string_lossy().into_owned();
            if let Ok(n) = name.parse::<u32>()
                && let Err(e) = sys.load(n)
            {
                ui::warn(&format!("{e:#}. It is skipped."));
            }
        }
        for f in etc::sync(root)? {
            ui::warn(&format!(
                "/etc/{f} was changed. To get the default back, delete that file and run Check again."
            ));
        }
        for f in ["passwd", "group", "shadow", "fstab"] {
            if fs::metadata(root.join("etc").join(f)).map_or(true, |m| m.len() == 0) {
                ui::bad(&format!("/etc/{f} is missing or empty."));
            }
        }
        let mut st = Store::open(root)?;
        let wanted = st.closure(sys.list()?.iter().flat_map(Version::paths));
        let broken = st.damaged(&wanted)?;
        // Last, because rebuilding a version needs its packages.
        let folders = || -> Result<()> {
            for v in sys.list()?.iter().filter(|v| !sys.intact(v)) {
                sys.create(v, &std::env::current_exe()?)?;
                ui::good(&format!("Version {} was damaged and is rebuilt.", v.number));
            }
            Ok(())
        };
        if broken.is_empty() {
            ui::good(&format!("All {} packages are intact.", wanted.len()));
            return folders();
        }
        ui::warn(&format!("{} damaged or missing packages:", broken.len()));
        for b in broken.iter().take(10) {
            say!("     {}", &b[33.min(b.len())..]);
        }
        if in_rescue() {
            net::need_internet()?;
        }
        st.forget(&broken)?;
        // Packages assembled here are not on the server, so report those instead.
        let mut lost = Vec::new();
        for b in &broken {
            if let Err(e) = st.fetch(std::slice::from_ref(b)) {
                lost.push(format!("{}: {e:#}", &b[33.min(b.len())..]));
            }
        }
        if lost.is_empty() {
            ui::good("All of them were downloaded again.");
            return folders();
        }
        bail!(
            "could not repair:\n  {}\nIf these belong to an app, remove it and install it again",
            lost.join("\n  ")
        )
    })
}

fn rescue_files() -> Result<()> {
    ui::title("Get my files");
    for m in ["ntfs3", "exfat", "ext4", "xfs", "vfat"] {
        let _ = sys::run("modprobe", &[m]);
    }
    let parts: Vec<PathBuf> = crate::init::block_devices()
        .into_iter()
        .filter(|d| disks::size_of(d) > 0 && !d.to_string_lossy().starts_with("/dev/sr"))
        .collect();
    let describe = |d: &PathBuf| -> Option<(String, String)> {
        let info = sys::run("blkid", &["-o", "export", &d.to_string_lossy()]).ok()?;
        let get = |k: &str| {
            info.lines()
                .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
                .unwrap_or("")
        };
        let kind = get("TYPE");
        (!kind.is_empty()).then(|| {
            (
                d.to_string_lossy().into_owned(),
                format!("{} {} {}", size(disks::size_of(d)), kind, get("LABEL")),
            )
        })
    };
    let items: Vec<(String, String)> = parts.iter().filter_map(describe).collect();
    ensure!(
        items.len() > 1,
        "plug in the drive to copy to, then try again"
    );
    let Some(from) = ui::menu("Copy FROM (it is opened read-only)", &items)? else {
        return Ok(());
    };
    say!();
    let Some(to) = ui::menu("Copy TO (files are added, nothing is erased)", &items)? else {
        return Ok(());
    };
    ensure!(from != to, "choose two different drives");
    let kind = |i: usize| {
        items[i]
            .1
            .split_whitespace()
            .nth(2)
            .unwrap_or("")
            .to_owned()
    };
    let open = |i: usize, at: &str, flags: libc::c_ulong| -> Result<disks::Opened> {
        let k = if kind(i) == "ntfs" {
            "ntfs3".into()
        } else {
            kind(i)
        };
        disks::open_any(Path::new(&items[i].0), at, &k, flags)
    };
    let src = open(from, "/run/from", sys::RDONLY)?;
    let dst = open(to, "/run/to", 0)?;
    // On ReviveOS and other Linux systems personal files are in home, on Windows in Users.
    let start = ["@home", "home", "Users"]
        .iter()
        .map(|s| src.0.0.join(s))
        .find(|p| p.is_dir())
        .unwrap_or_else(|| src.0.0.clone());
    say!("Measuring {}...", start.display());
    let total = weigh(&start);
    let free = store::free_space(&dst.0.0)?;
    ensure!(
        total < free,
        "{} to copy, but only {} free on the other drive",
        size(total),
        size(free)
    );
    if !ui::confirm(&format!("Copy {}?", size(total)))? {
        return Ok(());
    }
    let out = (1..)
        .map(|n| dst.0.0.join(format!("Rescued files {n}")))
        .find(|p| !p.exists())
        .context("no free folder name")?;
    let bar = ui::Progress::new("Copying", total);
    let mut failed = Vec::new();
    copy_all(&start, &out, &bar, &mut failed)?;
    bar.finish();
    store::sync(&dst.0.0)?;
    let name = out
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if failed.is_empty() {
        ui::good(&format!("Everything was copied to \"{name}\"."));
        return Ok(());
    }
    fs::write(out.join("NOT COPIED.txt"), failed.join("\n"))?;
    ui::warn(&format!(
        "{} files could not be read. The list is in \"{name}/NOT COPIED.txt\".",
        failed.len()
    ));
    Ok(())
}

/// Caches are large and rebuild themselves.
fn skip(name: &std::ffi::OsStr) -> bool {
    [".cache", "Trash", "node_modules", "target"]
        .iter()
        .any(|s| name == *s)
}

pub fn weigh(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| !skip(&e.file_name()))
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => weigh(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// Copies what it can and lists what it cannot, so one bad file never stops it.
pub fn copy_all(
    from: &Path,
    to: &Path,
    bar: &ui::Progress,
    failed: &mut Vec<String>,
) -> Result<()> {
    fs::create_dir_all(to)?;
    let list = match fs::read_dir(from) {
        Ok(l) => l,
        Err(e) => {
            failed.push(format!("{}: {e}", from.display()));
            return Ok(());
        }
    };
    for e in list.flatten() {
        if skip(&e.file_name()) {
            continue;
        }
        let dest = to.join(clean_name(&e.file_name().to_string_lossy()));
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            copy_all(&e.path(), &dest, bar, failed)?;
        } else if t.is_file() {
            let copied = fs::File::open(e.path()).and_then(|mut f| {
                let mut o = fs::File::create(&dest)?;
                let n = io::copy(&mut f, &mut o)?;
                o.flush()?;
                Ok(n)
            });
            match copied {
                Ok(n) => bar.add(n),
                Err(err) if err.kind() == io::ErrorKind::StorageFull => {
                    return Err(err).context("the drive is full");
                }
                Err(err) => failed.push(format!("{}: {err}", e.path().display())),
            }
        }
    }
    Ok(())
}

/// USB drives often use formats that forbid these characters.
fn clean_name(n: &str) -> String {
    n.replace(['<', '>', ':', '"', '\\', '|', '?', '*'], "_")
}

/// Rebuilds the system's own users after damage. Used by the helper and by hand.
pub fn fix_users() -> Result<()> {
    activate::users(Path::new("/"))
}
