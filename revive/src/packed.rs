//! The packages an offline ISO carries: the same files, with the same signatures, that
//! cache.nixos.org has, made by `tools/offline.py`. They are read from the drive when they are
//! needed and never loaded into memory together.

use crate::sys::{self, Mounted};
use anyhow::Result;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const AT: &str = "/run/packed";

/// Finds the drive once and keeps it open. `None` with the normal, small ISO.
pub fn folder() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let dir = Path::new(AT).join("packages");
            (dir.is_dir() || (crate::repair::in_rescue() && open(&dir))).then_some(dir)
        })
        .as_deref()
}

fn open(dir: &Path) -> bool {
    let keep = |m: Mounted| {
        let ours = dir.is_dir();
        if ours {
            // Stays open as long as this system runs.
            std::mem::forget(m);
        }
        ours
    };
    let _ = sys::run("modprobe", &["isofs"]);
    let on_drive = crate::init::block_devices()
        .into_iter()
        .filter_map(|dev| Mounted::new(dev, AT, "iso9660", sys::RDONLY, "").ok())
        .any(keep);
    if on_drive {
        return true;
    }
    // Started through Ventoy, the ISO is a file on the stick.
    let Some(stick) = crate::kit::stick() else {
        return false;
    };
    crate::kit::isos(&stick.at)
        .iter()
        .filter(|f| f.to_string_lossy().contains("offline"))
        .filter(|f| sys::run("mount", &["-o", "ro,loop", &f.to_string_lossy(), AT]).is_ok())
        .any(|_| keep(Mounted(AT.into())))
}

/// The edition it was made for, "home" or "server".
pub fn edition() -> Option<String> {
    let text = fs::read_to_string(folder()?.join("edition")).ok()?;
    Some(text.trim().to_owned())
}

/// A file as cache.nixos.org names it.
pub fn file(name: &str) -> Option<File> {
    File::open(folder()?.join(name)).ok()
}

/// Whether a package can be installed without internet.
pub fn has(path: &str) -> bool {
    let name = crate::store::base_name(path);
    crate::store::valid_name(name)
        && folder().is_some_and(|d| d.join(format!("{}.narinfo", &name[..32])).exists())
}

/// Installing needs the internet, unless the drive has everything.
pub fn or_internet() -> Result<()> {
    if folder().is_some() {
        return Ok(());
    }
    crate::net::need_internet()
}

/// True if only the packages on the drive can be installed.
pub fn alone() -> bool {
    if folder().is_none() {
        return false;
    }
    crate::say!("Looking for an internet connection...");
    !crate::net::online()
}
