//! What the file manager does to files: `revive files COMMAND ...`. The window stays usable
//! meanwhile. Progress and results are JSON lines, errors go to stderr.

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

pub fn main(args: &[String]) -> Result<()> {
    let Some((command, rest)) = args.split_first() else {
        bail!("nothing to do");
    };
    let first = || rest.first().map(Path::new).context("which file?");
    let paths = |from: usize| {
        rest.iter()
            .skip(from)
            .map(PathBuf::from)
            .collect::<Vec<_>>()
    };
    match command.as_str() {
        "copy" => transfer(first()?, &paths(1), false),
        "move" => transfer(first()?, &paths(1), true),
        "rename" => rename(first()?, rest.get(1).context("which name?")?),
        "folder" => {
            let made = free_name(first()?);
            fs::create_dir(&made).with_context(|| format!("making {}", made.display()))?;
            made_it(&[made]);
            Ok(())
        }
        "trash" => trash(&paths(0)),
        "restore" => paths(0).iter().try_for_each(|p| restore(p)),
        "delete" => paths(0).iter().try_for_each(|p| delete(p)),
        "find" => find(first()?, &rest[1..].join(" ")),
        "drives" => drives(),
        "size" => {
            println!(
                "{}",
                json!({"size": paths(0).iter().map(|p| size(p)).sum::<u64>()})
            );
            Ok(())
        }
        other => bail!("unknown command {other}"),
    }
}

fn made_it(paths: &[PathBuf]) {
    println!("{}", json!({"made": paths}));
}

fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

/// `photo.jpg`, or `photo (2).jpg` if that is taken, and so on.
fn free_name(want: &Path) -> PathBuf {
    if !exists(want) {
        return want.to_owned();
    }
    let dir = want.parent().unwrap_or(Path::new("/"));
    let name = want.file_name().unwrap_or_default().to_string_lossy();
    // Folders may have dots in their names that are not endings.
    let split = if want.is_dir() {
        None
    } else {
        name.rfind('.').filter(|i| *i > 0)
    };
    let (stem, end) = name.split_at(split.unwrap_or(name.len()));
    (2..)
        .map(|n| dir.join(format!("{stem} ({n}){end}")))
        .find(|p| !exists(p))
        .unwrap_or_else(|| want.to_owned())
}

fn size(p: &Path) -> u64 {
    let Ok(m) = fs::symlink_metadata(p) else {
        return 0;
    };
    if !m.is_dir() {
        return m.len();
    }
    fs::read_dir(p)
        .map(|d| d.flatten().map(|e| size(&e.path())).sum())
        .unwrap_or(0)
}

/// Tells the window how far it is, a few times a second.
struct Bar {
    done: u64,
    total: u64,
    told: Instant,
}

impl Bar {
    fn add(&mut self, n: u64, name: &Path) {
        self.done += n;
        if self.told.elapsed().as_millis() > 200 {
            self.told = Instant::now();
            let name = name.file_name().unwrap_or_default().to_string_lossy();
            println!(
                "{}",
                json!({"at": self.done as f64 / self.total.max(1) as f64, "name": name})
            );
        }
    }
}

fn transfer(to: &Path, from: &[PathBuf], moving: bool) -> Result<()> {
    ensure!(to.is_dir(), "{} is not a folder", to.display());
    let real = to.canonicalize()?;
    for p in from {
        ensure!(exists(p), "{} is not there any more", p.display());
        let inside = !p.is_symlink() && p.is_dir() && real.starts_with(p.canonicalize()?);
        ensure!(!inside, "a folder cannot go into itself");
    }
    let mut bar = Bar {
        done: 0,
        total: from.iter().map(|p| size(p)).sum(),
        told: Instant::now(),
    };
    let mut made = Vec::new();
    for p in from {
        let name = p.file_name().context("this cannot be copied")?;
        if moving
            && p.parent()
                .is_some_and(|d| d.canonicalize().is_ok_and(|d| d == real))
        {
            continue;
        }
        let end = free_name(&to.join(name));
        // On the same drive a move only changes the name.
        if !(moving && fs::rename(p, &end).is_ok()) {
            if let Err(e) = copy(p, &end, &mut bar) {
                // Nothing half-finished stays behind. The original is untouched.
                let _ = delete(&end);
                return Err(e);
            }
            if moving {
                delete(p)?;
            }
        }
        made.push(end);
    }
    made_it(&made);
    Ok(())
}

fn copy(from: &Path, to: &Path, bar: &mut Bar) -> Result<()> {
    let said = || format!("copying {}", from.display());
    let m = fs::symlink_metadata(from).with_context(said)?;
    if m.is_symlink() {
        symlink(fs::read_link(from)?, to).with_context(said)?;
        return Ok(());
    }
    if m.is_dir() {
        fs::create_dir(to).with_context(said)?;
        for e in fs::read_dir(from).with_context(said)? {
            let e = e.with_context(said)?;
            copy(&e.path(), &to.join(e.file_name()), bar)?;
        }
    } else if m.is_file() {
        let mut input = File::open(from).with_context(said)?;
        let mut output = File::create_new(to).with_context(said)?;
        let mut buf = vec![0; 1 << 20];
        loop {
            let n = input.read(&mut buf).with_context(said)?;
            if n == 0 {
                break;
            }
            output.write_all(&buf[..n]).with_context(said)?;
            bar.add(n as u64, from);
        }
        // A full stick or drive often only complains here.
        output.sync_all().with_context(said)?;
        if let Ok(t) = m.modified() {
            let _ = output.set_modified(t);
        }
    } else {
        // Sockets and the like mean nothing in another place.
        return Ok(());
    }
    // Sticks with a Windows file system know no rights.
    let _ = fs::set_permissions(to, m.permissions());
    Ok(())
}

fn delete(p: &Path) -> Result<()> {
    let m = fs::symlink_metadata(p).with_context(|| format!("deleting {}", p.display()))?;
    if m.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
    .with_context(|| format!("deleting {}", p.display()))?;
    // In the trash, the note about where it came from goes too.
    if let Some(note) = note_of(p) {
        let _ = fs::remove_file(note);
    }
    Ok(())
}

fn rename(from: &Path, name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && !name.contains('/') && name != "." && name != "..",
        "this name is not possible"
    );
    let to = from.with_file_name(name);
    ensure!(!exists(&to), "there is already something called {name}");
    fs::rename(from, &to).with_context(|| format!("renaming {}", from.display()))?;
    made_it(&[to]);
    Ok(())
}

fn trash(paths: &[PathBuf]) -> Result<()> {
    let bin = trash_folder()?.join("files");
    let before: Vec<_> = names(&bin);
    let done = Command::new("gio")
        .arg("trash")
        .arg("--")
        .args(paths)
        .status()
        .context("starting gio")?;
    ensure!(done.success(), "not everything could go to the trash");
    let new = names(&bin).into_iter().filter(|p| !before.contains(p));
    made_it(&new.collect::<Vec<_>>());
    Ok(())
}

fn names(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn trash_folder() -> Result<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME").context("no home folder")?);
    Ok(std::env::var_os("XDG_DATA_HOME")
        .map_or_else(|| home.join(".local/share"), PathBuf::from)
        .join("Trash"))
}

/// The note that belongs to something lying directly in the trash.
fn note_of(p: &Path) -> Option<PathBuf> {
    let bin = trash_folder().ok()?;
    if p.parent()? != bin.join("files") {
        return None;
    }
    let mut name = p.file_name()?.to_owned();
    name.push(".trashinfo");
    Some(bin.join("info").join(name))
}

fn restore(p: &Path) -> Result<()> {
    let note = note_of(p).context("this is not in the trash")?;
    let text = fs::read_to_string(&note).context("nobody noted where this was")?;
    let old = text
        .lines()
        .find_map(|l| l.strip_prefix("Path="))
        .context("nobody noted where this was")?;
    let to = free_name(Path::new(&decode(old)));
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::rename(p, &to).is_err() {
        let mut bar = Bar {
            done: 0,
            total: size(p),
            told: Instant::now(),
        };
        copy(p, &to, &mut bar)?;
        delete(p)?;
    }
    let _ = fs::remove_file(note);
    made_it(&[to]);
    Ok(())
}

/// `%20` and the like.
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let code = (b[i] == b'%')
            .then(|| {
                s.get(i + 1..i + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            })
            .flatten();
        out.push(code.unwrap_or(b[i]));
        i += if code.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Looks for names below a folder, the nearest ones first. Hidden folders are left out.
fn find(dir: &Path, words: &str) -> Result<()> {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    ensure!(!words.is_empty(), "nothing to look for");
    let mut level = vec![dir.to_owned()];
    let mut left = 500;
    while !level.is_empty() && left > 0 {
        let mut below = Vec::new();
        for e in level
            .iter()
            .filter_map(|d| fs::read_dir(d).ok())
            .flatten()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(m) = e.metadata() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let low = name.to_lowercase();
            if left > 0 && words.iter().all(|w| low.contains(w)) {
                left -= 1;
                println!("{}", entry(&e.path(), &name, &m));
            }
            // Links are not followed, so it cannot go in circles.
            if m.is_dir() {
                below.push(e.path());
            }
        }
        level = below;
    }
    Ok(())
}

/// The same names as in Qt's list of a folder.
fn entry(path: &Path, name: &str, m: &fs::Metadata) -> Value {
    let end = Path::new(name)
        .extension()
        .unwrap_or_default()
        .to_string_lossy();
    json!({"fileName": name, "filePath": path, "fileSuffix": end, "fileIsDir": path.is_dir(),
           "fileSize": m.len(), "fileModified": m.mtime() * 1000})
}

/// Partitions a person would want to open, without those of the running system.
fn drives() -> Result<()> {
    let o = Command::new("lsblk")
        .args([
            "-J",
            "-b",
            "-o",
            "PATH,LABEL,SIZE,FSTYPE,MOUNTPOINTS,HOTPLUG,MODEL,TYPE,PKNAME",
        ])
        .output()
        .context("starting lsblk")?;
    let v: Value = serde_json::from_slice(&o.stdout).context("reading the list of drives")?;
    println!("{}", Value::from(places(&v["blockdevices"], "")));
    Ok(())
}

fn places(list: &Value, model: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for d in list.as_array().into_iter().flatten() {
        let model = d["model"].as_str().unwrap_or(model).trim();
        out.extend(places(&d["children"], model));
        let kind = d["fstype"].as_str().unwrap_or_default();
        let at: Vec<&str> = d["mountpoints"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let own = at.iter().any(|m| {
            !m.starts_with("/run/media/") && !m.starts_with("/mnt") && !m.starts_with("/media")
        });
        if own
            || [
                "",
                "swap",
                "crypto_LUKS",
                "LVM2_member",
                "linux_raid_member",
                "squashfs",
            ]
            .contains(&kind)
        {
            continue;
        }
        let bytes = d["size"].as_u64().unwrap_or(0);
        // Boot partitions are nothing to look at.
        if kind == "vfat" && bytes < 1_100_000_000 && !d["hotplug"].as_bool().unwrap_or(false) {
            continue;
        }
        // Ventoy's own helper, on sticks that start several systems.
        if d["label"] == "VTOYEFI" {
            continue;
        }
        let size = crate::ui::size(bytes);
        let name = d["label"]
            .as_str()
            .map_or_else(|| format!("{size} drive"), str::to_owned);
        out.push(json!({"dev": d["path"], "name": name, "about": format!("{model} {size}").trim(), "at": at.first(), "out": d["hotplug"]}));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("revive-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("a/inner")).unwrap();
        fs::create_dir_all(d.join("b")).unwrap();
        fs::write(d.join("a/one.txt"), "one").unwrap();
        fs::write(d.join("a/inner/two.tar.gz"), "two").unwrap();
        symlink("one.txt", d.join("a/link")).unwrap();
        d
    }

    #[test]
    fn copies_keep_both_and_moves_leave_nothing() {
        let d = folder("copy");
        let a = [d.join("a")];
        transfer(&d.join("b"), &a, false).unwrap();
        transfer(&d.join("b"), &a, false).unwrap();
        assert_eq!(fs::read_to_string(d.join("b/a/one.txt")).unwrap(), "one");
        assert_eq!(
            fs::read_to_string(d.join("b/a (2)/inner/two.tar.gz")).unwrap(),
            "two"
        );
        assert_eq!(
            fs::read_link(d.join("b/a/link")).unwrap(),
            Path::new("one.txt")
        );
        transfer(&d.join("b"), &[d.join("a/one.txt")], true).unwrap();
        assert!(!d.join("a/one.txt").exists() && d.join("b/one.txt").exists());
        // Into the folder where it already is: nothing happens.
        transfer(&d.join("b"), &[d.join("b/one.txt")], true).unwrap();
        assert!(d.join("b/one.txt").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn refuses_what_would_lose_files() {
        let d = folder("refuse");
        assert!(transfer(&d.join("a/inner"), &[d.join("a")], true).is_err());
        assert!(rename(&d.join("a"), "b").is_err());
        assert!(rename(&d.join("a"), "../c").is_err());
        assert!(transfer(&d.join("b"), &[d.join("gone")], false).is_err());
        assert!(d.join("a/one.txt").exists());
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn names_and_notes() {
        let d = folder("names");
        assert_eq!(free_name(&d.join("a/one.txt")), d.join("a/one (2).txt"));
        assert_eq!(free_name(&d.join("a/new")), d.join("a/new"));
        assert_eq!(decode("/home/sam/My%20file%C3%A9%"), "/home/sam/My fileé%");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn only_useful_drives() {
        let v = json!([
            {"path": "/dev/sda", "model": "Disk", "children": [
                {"path": "/dev/sda1", "fstype": "vfat", "size": 500_000_000, "mountpoints": ["/boot"], "hotplug": false},
                {"path": "/dev/sda2", "fstype": "btrfs", "size": 9_000_000_000u64, "mountpoints": ["/"], "hotplug": false},
                {"path": "/dev/sda3", "fstype": "ntfs", "label": "Windows", "size": 9_000_000_000u64, "mountpoints": [null], "hotplug": false}]},
            {"path": "/dev/sdb", "model": "Stick", "fstype": "exfat", "size": 8_000_000_000u64, "mountpoints": ["/run/media/sam/X"], "hotplug": true}]);
        let got = places(&v, "");
        let devs: Vec<_> = got.iter().map(|p| p["dev"].as_str().unwrap()).collect();
        assert_eq!(devs, ["/dev/sda3", "/dev/sdb"]);
        assert_eq!(got[1]["at"], "/run/media/sam/X");
    }
}
