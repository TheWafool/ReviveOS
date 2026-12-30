//! The `pkg` command.

use crate::boot::Boot;
use crate::catalog::{self, Catalog, Package};
use crate::store::{self, Store};
use crate::ui::{self, size};
use crate::version::{App, System, Version, now};
use crate::{activate, closed, config, flat, say, sys};
use anyhow::{Context, Result, bail, ensure};
use std::fs::{self, File};
use std::io::{self, IsTerminal};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const HELP: &str = "pkg: install and update software

  pkg search WORDS      find packages
  pkg install NAME...   install packages
  pkg remove NAME...    remove packages
  pkg list              what you installed
  pkg info NAME         details about a package
  pkg update            update the system and all packages
  pkg undo [NUMBER]     go back to the previous version, or to a chosen one
  pkg history           all versions you can go back to
  pkg clean             free disk space from old versions

Add -y to install, remove, update, undo or clean to skip the question.";

/// After an update the old system keeps running until the restart. The new version's own
/// program has to do the work by then, since only it knows how that version is made up.
fn hand_over(sys: &System, args: &[String]) {
    const DONE: &str = "REVIVE_HANDED_OVER";
    let running = std::fs::read_link("/run/current-system").unwrap_or_default();
    let Ok(v) = sys.current() else { return };
    let dir = sys.dir(v.number);
    if running == dir || std::env::var_os(DONE).is_some() || !dir.join("bin/pkg").exists() {
        return;
    }
    // Comes back only if it could not start. Then this program does its best.
    let _ = std::process::Command::new(dir.join("bin/pkg"))
        .args(args)
        .env(DONE, "1")
        .exec();
}

pub fn main(args: &[String]) -> Result<()> {
    // Commands that only print end quietly when their reader does, as in `pkg list | head`.
    // The others must finish their work either way.
    if args
        .first()
        .is_none_or(|c| ["search", "info", "list", "history"].contains(&c.as_str()))
    {
        // SAFETY: only restores the default handling, before any thread is started.
        unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    }
    let yes = args.iter().any(|a| a == "-y" || a == "--yes");
    let json = args.iter().any(|a| a == "--json");
    let words: Vec<String> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .cloned()
        .collect();
    let Some((command, rest)) = words.split_first() else {
        say!("{HELP}");
        return Ok(());
    };
    let sys = System::new("/");
    // Flathub's apps first, as this user: they need no administrator.
    let (flat, rest): (Vec<String>, Vec<String>) = rest
        .iter()
        .cloned()
        .partition(|n| n.starts_with(flat::MARK));
    let rest = rest.as_slice();
    if !flat.is_empty() {
        match command.as_str() {
            "install" | "i" | "add" => flat::install(&flat)?,
            "remove" | "rm" => flat::remove(&flat)?,
            "info" | "show" if json => return page_json(&sys, &flat),
            "info" | "show" => return info(&sys, &flat),
            _ => bail!("this does not work with apps from Flathub"),
        }
        if rest.is_empty() {
            return Ok(());
        }
    }
    let args: Vec<String> = args
        .iter()
        .filter(|a| !a.starts_with(flat::MARK))
        .cloned()
        .collect();
    let args = args.as_slice();
    if ["install", "i", "add", "remove", "rm", "update", "up"].contains(&command.as_str()) {
        hand_over(&sys, args);
    }
    match command.as_str() {
        "search" | "s" if json => return search_json(&sys, &rest.join(" ")),
        "store" => return store_json(&sys),
        "info" | "show" if json => return page_json(&sys, rest),
        "list" | "ls" if json => {
            let mut all = sys.current()?.apps;
            all.extend(flat::list().into_iter().map(|(name, version)| App {
                name,
                version,
                paths: Vec::new(),
            }));
            say!("{}", serde_json::to_string(&all)?);
            return Ok(());
        }
        "search" | "s" => return search(&sys, &rest.join(" ")),
        "list" | "ls" => return list(&sys),
        "info" => return info(&sys, rest),
        "history" => return history(&sys),
        "install" | "i" | "add" | "remove" | "rm" | "update" | "up" | "undo" | "clean" => {}
        "help" => {
            say!("{HELP}");
            return Ok(());
        }
        other => bail!("unknown command {other}. Run `pkg help` to see them all."),
    }
    if !sys::is_root() {
        if ["update", "up"].contains(&command.as_str())
            && let Err(e) = flat::update()
        {
            ui::warn(&format!("Apps from Flathub stay as they are: {e:#}"));
        }
        // Started from a window, the desktop's password window asks.
        let window = !io::stdin().is_terminal() && std::env::var_os("WAYLAND_DISPLAY").is_some();
        let mut ask = Command::new(if window { "pkexec" } else { "sudo" });
        let e = ask.arg("/run/current-system/bin/pkg").args(args).exec();
        bail!("this needs administrator rights: {e}");
    }
    let _lock = lock()?;
    match command.as_str() {
        "install" | "i" | "add" => install(&sys, rest, yes),
        "remove" | "rm" => remove(&sys, rest, yes),
        "update" | "up" => update(&sys, yes),
        "undo" => {
            let to = rest
                .first()
                .map(|n| n.parse().context("give a version number"))
                .transpose()?;
            undo(&sys, to, yes)
        }
        _ => clean(&sys, yes),
    }
}

/// Only one change at a time.
fn lock() -> Result<File> {
    let f = File::create("/run/revive.lock")?;
    // SAFETY: the descriptor is open for as long as the lock is held.
    let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    ensure!(rc == 0, "another install or update is still running");
    Ok(f)
}

/// The system number this PC was started with.
fn booted() -> Option<u32> {
    sys::cmdline_value("revive.system")?.parse().ok()
}

pub fn boot_for(sys: &System) -> Result<Boot<'_>> {
    let id = sys::cmdline_value("revive.root").context("the system disk is unknown")?;
    // Opening the folder makes the boot partition mount itself.
    fs::read_dir(sys.root.join("boot"))?.next();
    ensure!(
        fs::read_to_string("/proc/mounts")?
            .lines()
            .any(|l| l.contains(" /boot vfat ")),
        "the boot partition is not mounted"
    );
    Ok(Boot {
        sys,
        esp: sys.root.join("boot"),
        root_uuid: id,
    })
}

/// Writes `v` and makes it current, in the order that is safe if power is lost.
pub fn apply(
    sys: &System,
    v: &Version,
    tool: &Path,
    boot: Option<&Boot>,
    tested: bool,
) -> Result<()> {
    sys.create(v, tool)?;
    if let Some(b) = boot {
        b.write(v, tested)?;
    }
    sys.set_current(v.number)?;
    if !sys.is_live() {
        return Ok(());
    }
    if booted() == Some(v.system) {
        activate::live(v.number)
    } else {
        ui::good("Restart to use the new system. Until then nothing changes.");
        Ok(())
    }
}

fn tool_of(sys: &System, v: &Version) -> PathBuf {
    sys.dir(v.number).join("bin/revive")
}

fn next(sys: &System, from: &Version, reason: String) -> Result<Version> {
    Ok(Version {
        number: sys.next_number()?,
        created: now(),
        reason,
        ..from.clone()
    })
}

pub fn to_apps(store: &mut Store, catalog: &Catalog, packages: Vec<Package>) -> Result<Vec<App>> {
    let open: Vec<String> = packages
        .iter()
        .filter(|p| !p.closed)
        .flat_map(|p| p.paths.clone())
        .collect();
    store.fetch(&open)?;
    packages
        .into_iter()
        .map(|p| {
            let paths = if p.closed {
                closed::assemble(store, catalog, &p)?
            } else {
                p.paths
            };
            Ok(App {
                name: p.name,
                version: p.version,
                paths,
            })
        })
        .collect()
}

fn install(sys: &System, names: &[String], yes: bool) -> Result<()> {
    ensure!(
        !names.is_empty(),
        "say what to install, for example: pkg install firefox"
    );
    let cur = sys.current()?;
    let catalog = Catalog::load(&sys.root, cur.catalog)?;
    let mut names: Vec<String> = names.to_vec();
    names.sort();
    names.dedup();
    names.retain(|n| {
        let have = cur.apps.iter().any(|a| a.name == *n);
        if have {
            say!("{n} is already installed.");
        }
        !have
    });
    if names.is_empty() {
        return Ok(());
    }
    let packages = catalog.find(&names)?;
    let mut store = Store::open(&sys.root)?;
    let open: Vec<String> = packages
        .iter()
        .filter(|p| !p.closed)
        .flat_map(|p| p.paths.clone())
        .collect();
    let (down, disk) = store.cost(&open)?;
    for p in &packages {
        let note = if p.closed {
            "  (closed source, assembled on this PC)"
        } else {
            ""
        };
        say!("  {} {}{note}", p.name, p.version);
    }
    say!("Download {}, up to {} on disk.", size(down), size(disk));
    if !yes && down > 300_000_000 && !ui::confirm("Install?")? {
        return Ok(());
    }
    let apps = to_apps(&mut store, &catalog, packages)?;
    let mut v = next(sys, &cur, format!("installed {}", names.join(", ")))?;
    v.apps.extend(apps);
    v.apps.sort_by(|a, b| a.name.cmp(&b.name));
    apply(sys, &v, &tool_of(sys, &cur), None, true)?;
    ui::good(&format!(
        "Installed {}. Undo with `pkg undo`.",
        names.join(", ")
    ));
    for unit in names.iter().filter_map(|n| crate::services::unit(n)) {
        say!(
            "It has a background service that is off. Turn it on: sudo systemctl enable --now {unit}"
        );
    }
    Ok(())
}

fn remove(sys: &System, names: &[String], yes: bool) -> Result<()> {
    ensure!(!names.is_empty(), "say what to remove");
    let cur = sys.current()?;
    for n in names {
        ensure!(
            cur.apps.iter().any(|a| a.name == *n),
            "{n} is not something you installed. `pkg list` shows what is."
        );
    }
    if !yes && !ui::confirm(&format!("Remove {}?", names.join(", ")))? {
        return Ok(());
    }
    let mut v = next(sys, &cur, format!("removed {}", names.join(", ")))?;
    v.apps.retain(|a| !names.contains(&a.name));
    apply(sys, &v, &tool_of(sys, &cur), None, true)?;
    ui::good("Removed. The space is freed once you no longer need to undo, or with `pkg clean`.");
    Ok(())
}

fn update(sys: &System, yes: bool) -> Result<()> {
    let server = config::get(&sys.root, "server")
        .context("no update server is set yet. Add one to /etc/revive/revive.conf")?;
    let cur = sys.current()?;
    let Some(catalog) = catalog::update(&sys.root, &server, cur.catalog)? else {
        ui::good("Everything is up to date.");
        return Ok(());
    };
    let head = &catalog.header;
    let mut store = Store::open(&sys.root)?;
    let mut found = Vec::new();
    let mut kept = Vec::new();
    for a in &cur.apps {
        match catalog.find(std::slice::from_ref(&a.name)) {
            Ok(mut p) => found.push(p.remove(0)),
            Err(_) => {
                ui::warn(&format!(
                    "{} is no longer available. Your version stays.",
                    a.name
                ));
                kept.push(a.clone());
            }
        }
    }
    for p in &found {
        if let Some(old) = cur
            .apps
            .iter()
            .find(|a| a.name == p.name && a.version != p.version)
        {
            say!("  {} {} -> {}", p.name, old.version, p.version);
        }
    }
    let new_base = head.base != cur.base;
    let mut want = head.base.paths();
    want.extend(
        found
            .iter()
            .filter(|p| !p.closed)
            .flat_map(|p| p.paths.clone()),
    );
    let (down, disk) = store.cost(&want)?;
    say!(
        "Update from {}{}. Download {}, up to {} on disk.",
        head.date,
        if new_base {
            " with a new base system"
        } else {
            ""
        },
        size(down),
        size(disk)
    );
    if !yes && !ui::confirm("Update now?")? {
        return Ok(());
    }
    store.fetch(&want)?;
    // Closed apps take minutes to assemble. From the same source they would come out the same.
    if Catalog::load(&sys.root, cur.catalog).is_ok_and(|c| c.header.nixpkgs == head.nixpkgs) {
        found.retain(|p| {
            let old = cur.apps.iter().find(|a| a.name == p.name && p.closed);
            kept.extend(old.cloned());
            old.is_none()
        });
    }
    let mut apps = to_apps(&mut store, &catalog, found)?;
    apps.extend(kept);
    apps.sort_by(|a, b| a.name.cmp(&b.name));
    let mut v = next(sys, &cur, format!("updated to {}", head.date))?;
    v.catalog = head.id;
    v.apps = apps;
    let mut tool = tool_of(sys, &cur);
    if let Some(t) = &head.tool {
        let new = sys.root.join("nix/revive/tool.new");
        catalog::fetch_tool(&server, t, &new)?;
        tool = new;
    }
    let changed = new_base || fs::read(&tool)? != fs::read(tool_of(sys, &cur))?;
    if changed {
        v.base = head.base.clone();
        v.system = newest_system(sys)? + 1;
        if v.base.firmware != cur.base.firmware {
            firmware(sys, &mut store, &v)?;
        }
        apply(sys, &v, &tool, Some(&boot_for(sys)?), false)?;
    } else {
        apply(sys, &v, &tool, None, true)?;
    }
    store::remove(&sys.root.join("nix/revive/tool.new"))?;
    let freed = sys.clean(&mut store, &[])?;
    ui::good(&format!(
        "Updated. Freed {} from old versions.",
        size(freed)
    ));
    Ok(())
}

pub fn newest_system(sys: &System) -> Result<u32> {
    Ok(sys.list()?.iter().map(|v| v.system).max().unwrap_or(0))
}

/// Gets the firmware package only if a device here needs files from it, keeps those
/// files and drops the rest: the full set is close to 2 GB.
pub fn firmware(sys: &System, store: &mut Store, v: &Version) -> Result<()> {
    let modules = sys.root.join(v.base.modules.trim_start_matches('/'));
    let release = crate::boot::release_of(&modules)?;
    let dir = modules.join("lib/modules").join(release);
    let m = crate::modules::Modules::open(&dir)?;
    let mut wanted = false;
    for alias in crate::modules::present() {
        for d in m.for_alias(&alias) {
            if let Some(p) = m.path_of(&d) {
                wanted |=
                    !crate::modules::firmware_for(&d, &crate::modules::read_module(&p)?).is_empty();
            }
        }
    }
    if !wanted {
        return Ok(());
    }
    say!("Your hardware needs firmware files.");
    store.fetch(std::slice::from_ref(&v.base.firmware))?;
    let new = sys.root.join("nix/revive/firmware.new");
    store::remove(&new)?;
    let n = activate::pick_firmware(&store.on_disk(&v.base.firmware), &dir, &new)?;
    let to = sys.root.join("nix/revive/firmware");
    if n > 0 {
        store::sync(&new)?;
        store::remove(&to)?;
        fs::rename(&new, &to)?;
    }
    let mut keep = store.closure(store.entries().map(|e| e.name.clone()).collect::<Vec<_>>());
    keep.remove(store::base_name(&v.base.firmware));
    store.clean(&keep)?;
    ui::good(&format!("Kept {n} firmware files."));
    Ok(())
}

pub fn undo_to(sys: &System, target: &Version, boot: Option<&Boot>) -> Result<Version> {
    let cur = sys.current()?;
    let mut v = next(sys, target, format!("back to version {}", target.number))?;
    let same = target.system == cur.system && boot.is_none();
    if !same {
        v.system = newest_system(sys)? + 1;
    }
    let made;
    let boot = match (same, boot) {
        (true, _) => None,
        (false, Some(b)) => Some(b),
        (false, None) => {
            made = boot_for(sys)?;
            Some(&made)
        }
    };
    apply(sys, &v, &tool_of(sys, target), boot, true)?;
    Ok(v)
}

fn undo(sys: &System, to: Option<u32>, yes: bool) -> Result<()> {
    let cur = sys.current()?;
    let all = sys.list()?;
    let target = match to {
        Some(n) => all
            .into_iter()
            .find(|v| v.number == n)
            .with_context(|| format!("version {n} is gone"))?,
        None => all
            .into_iter()
            .rev()
            .find(|v| v.number < cur.number)
            .context("there is nothing to undo")?,
    };
    say!(
        "Going back from: {}\n             to: version {} ({})",
        cur.reason,
        target.number,
        target.reason
    );
    if !yes && !ui::confirm("Go back?")? {
        return Ok(());
    }
    undo_to(sys, &target, None)?;
    ui::good("Done. Your own files were not touched.");
    Ok(())
}

fn clean(sys: &System, yes: bool) -> Result<()> {
    if !yes
        && !ui::confirm(
            "Delete old versions except the last few? You cannot go back to deleted ones.",
        )?
    {
        return Ok(());
    }
    let mut store = Store::open(&sys.root)?;
    let running = booted().and_then(|b| sys.list().ok()?.into_iter().rev().find(|v| v.system == b));
    let also: Vec<u32> = running.iter().map(|v| v.number).collect();
    let freed = sys.clean(&mut store, &also)?;
    ui::good(&format!("Freed {}.", size(freed)));
    Ok(())
}

fn search(sys: &System, words: &str) -> Result<()> {
    let cur = sys.current()?;
    let hits = Catalog::load(&sys.root, cur.catalog)?.search(words, 20)?;
    if hits.is_empty() {
        say!("Nothing found for {words}.");
    }
    for p in hits {
        let have = if cur.apps.iter().any(|a| a.name == p.name) {
            " (installed)"
        } else {
            ""
        };
        say!("{} {}{have}\n    {}", p.name, p.version, p.about);
    }
    Ok(())
}

/// For the app store.
fn search_json(sys: &System, words: &str) -> Result<()> {
    let cur = sys.current()?;
    let hits = Catalog::load(&sys.root, cur.catalog)?.search(words, 300)?;
    // Apps before the many small packages.
    let (mut hits, rest): (Vec<_>, Vec<_>) = hits.into_iter().partition(|p| p.page.is_some());
    hits.extend(rest);
    hits.truncate(90);
    let out: Vec<_> = hits.iter().map(card).collect();
    say!("{}", serde_json::to_string(&out)?);
    Ok(())
}

/// What the store shows of a package in a list.
fn card(p: &Package) -> serde_json::Value {
    let mut v = serde_json::json!({"name": p.name, "version": p.version, "about": p.about, "closed": p.closed});
    if let Some(s) = &p.page {
        v["title"] = s.title.as_str().into();
        v["about"] = s.short.as_str().into();
        v["id"] = s.id.as_str().into();
        v["group"] = s.group.as_str().into();
        v["kinds"] = s.kinds.clone().into();
        v["icon"] = s.icon.as_str().into();
        v["stars"] = s.stars.clone().into();
        v["released"] = s.released.into();
        v["shot"] = s.shots.first().map(|s| s[0].as_str()).into();
    }
    v
}

fn store_json(sys: &System) -> Result<()> {
    let all = Catalog::load(&sys.root, sys.current()?.catalog)?.shown()?;
    let out: Vec<_> = all.iter().map(card).collect();
    say!("{}", serde_json::to_string(&out)?);
    Ok(())
}

/// One app's page: first what the catalog knows, then, on a second line, the size, which needs the internet.
fn page_json(sys: &System, names: &[String]) -> Result<()> {
    let found = Catalog::load(&sys.root, sys.current()?.catalog)?.find(names)?;
    let p = found.first().context("which package?")?;
    let mut v = card(p);
    v["program"] = p.program.as_deref().into();
    if let Some(s) = &p.page {
        v["text"] = s.text.clone().into();
        v["by"] = s.by.as_str().into();
        v["shots"] = serde_json::to_value(&s.shots)?;
        v["ratedAs"] = s.rated_as.as_str().into();
        v["web"] = s.web.as_str().into();
        v["license"] = s.license.as_str().into();
    }
    say!("{v}");
    if p.name.starts_with(flat::MARK) {
        say!("{}", flat::cost(&p.name)?);
    } else if !p.closed {
        let (down, disk) = Store::open(&sys.root)?.cost(&p.paths)?;
        say!(
            "{}",
            serde_json::json!({"down": size(down), "disk": size(disk)})
        );
    }
    Ok(())
}

fn info(sys: &System, names: &[String]) -> Result<()> {
    let cur = sys.current()?;
    for p in Catalog::load(&sys.root, cur.catalog)?.find(names)? {
        say!("{} {}\n  {}", p.name, p.version, p.about);
        if let Some(m) = &p.program {
            say!("  Start it with: {m}");
        }
        if p.name.starts_with(flat::MARK) {
            say!("  From Flathub. Runs in Flatpak's sandbox.");
        } else if p.closed {
            say!("  Closed source: assembled on this PC from the maker's download.");
        } else {
            let (down, disk) = Store::open(&sys.root)?.cost(&p.paths)?;
            say!("  Download {}, up to {} on disk.", size(down), size(disk));
        }
    }
    Ok(())
}

fn list(sys: &System) -> Result<()> {
    let cur = sys.current()?;
    let flat = flat::list();
    if cur.apps.is_empty() && flat.is_empty() {
        say!("You have not installed anything yet. Try `pkg search`.");
    }
    for a in cur.apps {
        say!("{} {}", a.name, a.version);
    }
    for (name, version) in flat {
        say!("{name} {version}");
    }
    Ok(())
}

pub fn date(seconds: u64) -> String {
    // Days to a calendar date (Howard Hinnant's method). Times are UTC.
    let z = (seconds / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let (h, min) = (seconds / 3600 % 24, seconds / 60 % 60);
    format!(
        "{y}-{m:02}-{:02} {h:02}:{min:02}",
        doy - (153 * mp + 2) / 5 + 1
    )
}

fn history(sys: &System) -> Result<()> {
    let cur = sys.current()?.number;
    for v in sys.list()? {
        let mark = if v.number == cur { "*" } else { " " };
        say!(
            "{mark} {:>4}  {} UTC  {}",
            v.number,
            date(v.created),
            v.reason
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        assert_eq!(super::date(0), "1970-01-01 00:00");
        assert_eq!(super::date(1_798_588_800), "2026-12-30 00:00");
        assert_eq!(super::date(951_782_400), "2000-02-29 00:00");
    }
}
