//! Starting on PCs without UEFI. GRUB sits at the start of the disk and starts the kernel from
//! inside the same boot files UEFI PCs use. Next to each boot file is a small text that says
//! where the kernel is in it, and while a system is on trial, a counter. See bios.cfg.

use crate::boot::place;
use crate::disks::{self, fat_id};
use crate::init::block_devices;
use crate::store;
use crate::sys::Mounted;
use anyhow::{Context, Result, ensure};
use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::FileExt;
use std::path::Path;

/// GRUB's two parts, in the rescue system.
const PARTS: &str = "/revive/bios";
/// The partition GRUB lives in on disks with a new (GPT) partition table.
pub const ROOM: &str = "ReviveOS start";
/// On old partition tables: before the first partition, but behind the place other systems use.
const OLD_TABLE_AT: u64 = 1024;
const SECTOR: usize = 512;
/// Program code in the first sector; behind it is the partition table.
const CODE: usize = 440;
const COUNTER: &str = "left";

/// True if this PC started the old way, so that its disk needs GRUB.
pub fn mode() -> bool {
    !Path::new("/sys/firmware/efi").exists()
}

/// GRUB's "environment block", the only kind of file it can write to: always 1024 bytes.
fn env(key: &str, value: &str) -> Vec<u8> {
    let mut b = format!("# GRUB Environment Block\n{key}={value}\n").into_bytes();
    b.resize(1024, b'#');
    b
}

/// The name of a boot file without its ending and trial counter.
fn stem(efi: &str) -> &str {
    efi.trim_end_matches(".efi")
        .split('+')
        .next()
        .unwrap_or(efi)
}

/// Where kernel, start archive and settings are in a boot file, as a line for bios.cfg.
pub fn guide(name: &str, uki: &[u8]) -> Result<String> {
    let damaged = "the boot file is damaged";
    let u16_at = |o: usize| -> Result<usize> {
        let b = uki.get(o..o + 2).context(damaged)?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let u32_at = |o: usize| -> Result<usize> {
        let b = uki.get(o..o + 4).context(damaged)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let pe = u32_at(0x3c)?;
    let table = pe + 24 + u16_at(pe + 20)?;
    let find = |want: &[u8; 8]| -> Result<(usize, usize)> {
        for i in 0..u16_at(pe + 6)? {
            let h = table + i * 40;
            if uki.get(h..h + 8) == Some(want) {
                return Ok((u32_at(h + 20)?, u32_at(h + 8)?));
            }
        }
        anyhow::bail!(damaged)
    };
    // GRUB counts in sectors. What is behind the end is zeros, which both parts allow.
    let area = |(at, len): (usize, usize)| -> Result<String> {
        ensure!(at.is_multiple_of(SECTOR), damaged);
        Ok(format!("{}+{}", at / SECTOR, len.div_ceil(SECTOR)))
    };
    let (at, len) = find(b".cmdline")?;
    let settings = String::from_utf8_lossy(uki.get(at..at + len).context(damaged)?)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\'', r"'\''");
    let kind = match crate::boot::system_of(name) {
        Some(n) => format!("system {n}"),
        None => "rescue".into(),
    };
    Ok(format!(
        "{kind} {} {} '{settings}'\n",
        area(find(b".linux\0\0")?)?,
        area(find(b".initrd\0")?)?
    ))
}

/// Makes a boot file known to GRUB. `tries` is how often it may fail to start.
pub fn announce(dir: &Path, name: &str, uki: &[u8], tries: Option<u32>) -> Result<()> {
    let stem = stem(name);
    let counter = format!("{stem}.try");
    match tries {
        Some(n) => place(dir, &counter, &env(COUNTER, &n.to_string()))?,
        None => forget_file(&dir.join(counter))?,
    }
    // Last, because GRUB offers what has a guide.
    place(dir, &format!("{stem}.boot"), guide(name, uki)?.as_bytes())
}

/// Takes a boot file out of GRUB's menu. Goes before removing the file itself.
pub fn forget(dir: &Path, name: &str) -> Result<()> {
    for end in ["boot", "try"] {
        forget_file(&dir.join(format!("{}.{end}", stem(name))))?;
    }
    Ok(())
}

fn forget_file(p: &Path) -> Result<()> {
    match fs::remove_file(p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", p.display()))
        }
        _ => Ok(()),
    }
}

/// True while the running system has not proven yet that it starts.
pub fn on_trial() -> bool {
    crate::sys::cmdline_value("revive.trial").is_some()
}

/// The running system works: it no longer counts down.
pub fn proven() -> Result<()> {
    let n = crate::sys::cmdline_value("revive.system").context("which system is this?")?;
    forget_file(Path::new(&format!("/boot/EFI/Linux/revive-{n}.try")))?;
    store::sync(Path::new("/boot"))
}

/// Starts one entry once, at the next start.
pub fn next_start(entry: &str) -> Result<()> {
    let id = match crate::boot::system_of(entry) {
        Some(n) => format!("system-{n}"),
        None => "rescue".into(),
    };
    // Its own boot partition if this is an installed system, otherwise each one there is.
    let own = fs::read_to_string("/etc/fstab")
        .ok()
        .and_then(|t| disks::boot_id(&t));
    let mut done = false;
    for d in block_devices() {
        let Some(id_here) = fat_id(&d) else {
            continue;
        };
        if own.as_ref().is_some_and(|o| *o != id_here) {
            continue;
        }
        let Ok(at) = Mounted::new(&d, "/run/revive-start", "vfat", 0, "umask=0077") else {
            continue;
        };
        // Written in place: GRUB must find a whole file there.
        let file = at.0.join("EFI/Linux/next.env");
        if let Ok(f) = OpenOptions::new().write(true).open(&file) {
            f.write_all_at(&env("next", &id), 0)?;
            f.sync_all()?;
            done = true;
        }
    }
    ensure!(done, "the boot partition was not found");
    Ok(())
}

/// Finds the room for GRUB: first sector and number of sectors.
fn room(disk: &str) -> Result<(u64, u64)> {
    let t = crate::setup::table_of(disk)?;
    ensure!(
        t["sectorsize"].as_u64().unwrap_or(512) == SECTOR as u64,
        "PCs without UEFI cannot start from this kind of disk"
    );
    let parts = t["partitions"].as_array().cloned().unwrap_or_default();
    if t["label"] == "gpt" {
        let p = parts
            .iter()
            .find(|p| p["name"] == ROOM)
            .context("the disk has no room for the start program")?;
        return p["start"]
            .as_u64()
            .zip(p["size"].as_u64())
            .context("the partition table is not readable");
    }
    let first = parts.iter().filter_map(|p| p["start"].as_u64()).min();
    Ok((
        OLD_TABLE_AT,
        first.unwrap_or(2048).saturating_sub(OLD_TABLE_AT),
    ))
}

/// GRUB's two parts, joined for a place on a disk.
fn joined(first: &[u8], core: &[u8], at: u64) -> Result<(Vec<u8>, Vec<u8>)> {
    ensure!(
        first.len() == SECTOR && core.len() > SECTOR,
        "the start program is damaged"
    );
    let mut first = first.to_vec();
    let mut core = core.to_vec();
    core.resize(core.len().next_multiple_of(SECTOR), 0);
    let rest = u16::try_from(core.len() / SECTOR - 1)?;
    // The first sector knows where the second part is, and that one where the rest of it is.
    first[0x5c..0x64].copy_from_slice(&at.to_le_bytes());
    // As GRUB's own installer does it: use the drive the PC says it started from.
    first[0x64] = 0xff;
    first[0x66..0x68].fill(0x90);
    core[0x1f4..0x1fc].copy_from_slice(&(at + 1).to_le_bytes());
    core[0x1fc..0x1fe].copy_from_slice(&rest.to_le_bytes());
    core[0x1fe..0x200].copy_from_slice(&0x820u16.to_le_bytes());
    Ok((first, core))
}

/// Puts GRUB on the disk. With `keep_old`, what started there before gets a menu entry.
pub fn install(disk: &str, esp: &Path, keep_old: bool) -> Result<()> {
    let part = |n: &str| -> Result<Vec<u8>> {
        let p = Path::new(PARTS).join(n);
        fs::read(&p).with_context(|| format!("reading {}", p.display()))
    };
    let (at, space) = room(disk)?;
    let (first, core) = joined(&part("boot.img")?, &part("core.img")?, at)?;
    ensure!(
        (core.len() / SECTOR) as u64 <= space,
        "this disk is divided in an old way that leaves no room for the start program. ReviveOS can only use the whole disk"
    );
    let dir = esp.join("EFI/Linux");
    if !dir.join("next.env").exists() {
        place(&dir, "next.env", &env("next", ""))?;
    }
    write(Path::new(disk), &dir, at, &first, &core, keep_old)
}

fn write(
    disk: &Path,
    dir: &Path,
    at: u64,
    first: &[u8],
    core: &[u8],
    keep_old: bool,
) -> Result<()> {
    let f = File::options()
        .read(true)
        .write(true)
        .open(disk)
        .with_context(|| format!("opening {}", disk.display()))?;
    let mut old = [0u8; SECTOR];
    f.read_exact_at(&mut old, 0)?;
    let ours = old[..CODE] == first[..CODE];
    if keep_old && !ours && old[SECTOR - 2..] == [0x55, 0xaa] && old[..CODE].iter().any(|b| *b != 0)
    {
        place(dir, "before.bin", &old)?;
    }
    f.write_all_at(core, at * SECTOR as u64)?;
    f.sync_all()?;
    let mut new = first.to_vec();
    new[CODE..].copy_from_slice(&old[CODE..]);
    new[SECTOR - 2..].copy_from_slice(&[0x55, 0xaa]);
    // Many old PCs only start from a disk where some partition is marked as the one to start.
    let marks = [446, 462, 478, 494];
    if marks.iter().all(|m| new[*m] & 0x80 == 0) {
        new[446] = 0x80;
    }
    // Last, because it is what makes the PC use the rest.
    f.write_all_at(&new, 0)?;
    f.sync_all()?;
    let mut back = vec![0u8; core.len()];
    f.read_exact_at(&mut back, at * SECTOR as u64)?;
    ensure!(back == core, "the disk does not store data correctly");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_counters() {
        assert_eq!(stem("revive-12+3-0.efi"), "revive-12");
        assert_eq!(stem(crate::boot::RESCUE), "revive-rescue");
        let e = env("left", "3");
        assert_eq!(e.len(), 1024);
        assert!(e.starts_with(b"# GRUB Environment Block\nleft=3\n###"));
    }

    /// The other system's partition table and start program survive.
    #[test]
    fn first_sector() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("revive-bios-{}", std::process::id()));
        fs::create_dir_all(&dir)?;
        let disk = dir.join("disk");
        let mut old = vec![7u8; 1 << 20];
        old[446..510].fill(0);
        old[462] = 0x80;
        old[510..512].copy_from_slice(&[0x55, 0xaa]);
        fs::write(&disk, &old)?;
        let (first, core) = joined(&[1; 512], &vec![2; 5000], 1024)?;
        assert_eq!(core.len(), 5120);
        write(&disk, &dir, 1024, &first, &core, true)?;
        // A second time must not take our own program for the other system's.
        write(&disk, &dir, 1024, &first, &core, true)?;
        let new = fs::read(&disk)?;
        assert_eq!(new[..CODE], first[..CODE]);
        assert_eq!(new[CODE..512], old[CODE..512], "partition table");
        assert_eq!(new[512..1024 * 512], old[512..1024 * 512]);
        assert_eq!(new[1024 * 512..][..core.len()], core);
        assert_eq!(fs::read(dir.join("before.bin"))?, old[..512]);
        fs::remove_dir_all(&dir)?;
        Ok(())
    }
}
