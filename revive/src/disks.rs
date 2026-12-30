//! Looking at disks and finding ReviveOS on them.

use crate::init::{block_devices, btrfs_id};
use crate::sys::{self, Mounted};
use crate::version::System;
use anyhow::{Context, Result, ensure};
use std::fs::{self, File};
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

pub const TARGET: &str = "/target";

pub struct Disk {
    pub dev: String,
    pub size: u64,
    pub model: String,
    pub usb: bool,
}

fn attr(name: &str, file: &str) -> String {
    fs::read_to_string(format!("/sys/class/block/{name}/{file}"))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

pub fn size_of(dev: &Path) -> u64 {
    let name = dev
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    attr(&name, "size").parse::<u64>().unwrap_or(0) * 512
}

/// Whole disks that could hold a system. Leaves out the drive we started from.
pub fn disks() -> Vec<Disk> {
    let own = medium().map(|m| m.dev).or_else(|| {
        let s = crate::kit::stick()?;
        Some(split_partition(&s.dev).map_or_else(|_| s.dev.to_string_lossy().into_owned(), |d| d.0))
    });
    block_devices()
        .into_iter()
        .filter_map(|d| {
            let name = d.file_name()?.to_string_lossy().into_owned();
            let sys = format!("/sys/class/block/{name}");
            let real = fs::canonicalize(&sys).ok()?;
            let whole = !Path::new(&format!("{sys}/partition")).exists();
            let skip = name.starts_with("sr")
                || attr(&name, "ro") == "1"
                || real.to_string_lossy().contains("/virtual/");
            let ours = own
                .as_ref()
                .is_some_and(|o| o.starts_with(&*d.to_string_lossy()));
            let size = size_of(&d);
            (whole && !skip && !ours && size > 0).then(|| Disk {
                dev: d.to_string_lossy().into_owned(),
                size,
                model: attr(&name, "device/model"),
                usb: real.to_string_lossy().contains("/usb"),
            })
        })
        .collect()
}

pub struct Part {
    pub dev: PathBuf,
    pub number: u32,
    pub size: u64,
    /// What is on it, such as "Windows files". None for start files and empty ones.
    pub kind: Option<&'static str>,
}

/// The partitions of a disk.
pub fn parts(disk: &str) -> Vec<Part> {
    let name = Path::new(disk)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    block_devices()
        .into_iter()
        .filter_map(|dev| {
            let n = dev.file_name()?.to_string_lossy().into_owned();
            let file = format!("/sys/class/block/{name}/{n}/partition");
            let number = fs::read_to_string(file).ok()?.trim().parse().ok()?;
            Some(Part {
                number,
                size: size_of(&dev),
                kind: kind_on(&dev),
                dev,
            })
        })
        .collect()
}

fn kind_on(dev: &Path) -> Option<&'static str> {
    let mut b = vec![0u8; 0x10048];
    File::open(dev).ok()?.read_exact_at(&mut b, 0).ok()?;
    kind_of(&b, &attr_line(dev, "PARTNAME="))
}

/// What is on a disk, in words, such as "Windows files and Linux". Empty if there is nothing.
pub fn holds(disk: &str) -> String {
    let parts = parts(disk);
    let mut found: Vec<&str> = parts.iter().filter_map(|p| p.kind).collect();
    if parts.is_empty() {
        found.extend(kind_on(Path::new(disk)));
    } else if found.is_empty() {
        found.push("other data");
    }
    let mut seen = Vec::new();
    found.retain(|k| {
        !seen.contains(k) && {
            seen.push(*k);
            true
        }
    });
    match found.split_last() {
        Some((last, [])) => (*last).to_owned(),
        Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
        None => String::new(),
    }
}

fn attr_line(dev: &Path, key: &str) -> String {
    let name = dev.file_name().unwrap_or_default().to_string_lossy();
    attr(&name, "uevent")
        .lines()
        .find_map(|l| l.strip_prefix(key))
        .unwrap_or_default()
        .to_owned()
}

/// Recognizes a filesystem by its first bytes.
fn kind_of(b: &[u8], label: &str) -> Option<&'static str> {
    let at = |o: usize, m: &[u8]| b.get(o..o + m.len()) == Some(m);
    if at(0x10040, b"_BHRfS_M") {
        Some(if label == "ReviveOS" {
            "ReviveOS"
        } else {
            "Linux"
        })
    } else if at(3, b"NTFS    ") || at(3, b"-FVE-FS-") {
        Some("Windows files")
    } else if at(0x438, &[0x53, 0xef]) || at(0, b"XFSB") || at(0, b"LUKS") {
        Some("Linux")
    } else if at(3, b"EXFAT   ") {
        Some("files")
    } else if at(0x52, b"FAT32") || at(0x36, b"FAT1") {
        // Start files of a system, which is named by its other partitions.
        (!label.to_lowercase().contains("efi") && label != "ReviveOS boot").then_some("files")
    } else {
        None
    }
}

/// The id of a FAT32 filesystem, written like 1A2B-3C4D.
pub fn fat_id(dev: &Path) -> Option<String> {
    let mut b = [0u8; 512];
    File::open(dev).ok()?.read_exact_at(&mut b, 0).ok()?;
    (&b[0x52..0x57] == b"FAT32" && b[510..] == [0x55, 0xaa]).then(|| {
        format!(
            "{:02X}{:02X}-{:02X}{:02X}",
            b[0x46], b[0x45], b[0x44], b[0x43]
        )
    })
}

/// Where the rescue system was started from: a disk area with our boot file in it.
pub struct Medium {
    pub dev: String,
    offset: u64,
    size: u64,
}

/// Finds the start and length, in bytes, of EFI partitions in a GPT.
pub fn efi_areas(dev: &Path) -> Vec<(u64, u64)> {
    const EFI: [u8; 16] = [
        0x28, 0x73, 0x2a, 0xc1, 0x1f, 0xf8, 0xd2, 0x11, 0xba, 0x4b, 0x00, 0xa0, 0xc9, 0x3e, 0xc9,
        0x3b,
    ];
    let Ok(f) = File::open(dev) else {
        return Vec::new();
    };
    let mut head = [0u8; 92];
    if f.read_exact_at(&mut head, 512).is_err() || &head[..8] != b"EFI PART" {
        return Vec::new();
    }
    let u32_at =
        |b: &[u8], o: usize| u64::from(u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
    let u64_at = |b: &[u8], o: usize| u32_at(b, o) | u32_at(b, o + 4) << 32;
    let (table, count, step) = (
        u64_at(&head, 72),
        u32_at(&head, 80).min(256),
        u32_at(&head, 84),
    );
    let mut out = Vec::new();
    for i in 0..count {
        let mut e = [0u8; 48];
        if f.read_exact_at(&mut e, table * 512 + i * step).is_ok() && e[..16] == EFI {
            let (first, last) = (u64_at(&e, 32), u64_at(&e, 40));
            out.push((first * 512, (last.saturating_sub(first) + 1) * 512));
        }
    }
    out
}

/// The label of a FAT filesystem at an offset.
pub fn fat_label(dev: &Path, offset: u64) -> Option<String> {
    let mut b = [0u8; 512];
    File::open(dev).ok()?.read_exact_at(&mut b, offset).ok()?;
    let at = if &b[0x52..0x57] == b"FAT32" {
        0x47
    } else {
        0x2b
    };
    Some(String::from_utf8_lossy(&b[at..at + 11]).trim().to_owned())
}

pub fn medium() -> Option<Medium> {
    for d in block_devices() {
        for (offset, size) in efi_areas(&d) {
            if fat_label(&d, offset).as_deref() == Some("REVIVE-ISO") {
                return Some(Medium {
                    dev: d.to_string_lossy().into_owned(),
                    offset,
                    size,
                });
            }
        }
    }
    None
}

/// The complete rescue system as one boot file, from the USB drive or the disk.
pub fn rescue_image() -> Result<Vec<u8>> {
    if let Some(m) = medium() {
        let dev = sys::loop_device(Path::new(&m.dev), m.offset, m.size)?;
        let at = Mounted::new(dev, "/run/medium", "vfat", sys::RDONLY, "")?;
        return fs::read(at.0.join("EFI/BOOT/BOOTX64.EFI")).context("reading the rescue system");
    }
    // Started through the menu of a repair stick, where our ISO is a file.
    if let Some((file, offset, size)) = crate::kit::stick().and_then(|s| crate::kit::image(&s.at)) {
        let dev = sys::loop_device(&file, offset, size)?;
        let at = Mounted::new(dev, "/run/medium", "vfat", sys::RDONLY, "")?;
        return fs::read(at.0.join("EFI/BOOT/BOOTX64.EFI")).context("reading the rescue system");
    }
    for d in block_devices() {
        if fat_id(&d).is_none() {
            continue;
        }
        if let Ok(at) = Mounted::new(&d, "/run/medium", "vfat", sys::RDONLY, "")
            && let Ok(data) = fs::read(at.0.join("EFI/Linux").join(crate::boot::RESCUE))
        {
            return Ok(data);
        }
    }
    anyhow::bail!("the drive with the rescue system was not found")
}

/// An installed ReviveOS, mounted under /target until this value goes away.
pub struct Installed {
    // Dropped in this order: inner folders first.
    pub boot: Option<Mounted>,
    _home: Option<Mounted>,
    _nix: Mounted,
    _root: Mounted,
    pub sys: System,
    pub id: String,
    pub dev: PathBuf,
    pub boot_id: Option<String>,
}

/// The boot partition's id, from the text of /etc/fstab.
pub fn boot_id(fstab: &str) -> Option<String> {
    let line = fstab
        .lines()
        .find(|l| l.split_whitespace().nth(1) == Some("/boot"))?;
    let id = line.strip_prefix("UUID=")?.split_whitespace().next()?;
    Some(id.to_owned())
}

pub fn mount_system(dev: &Path) -> Result<Installed> {
    let id = btrfs_id(dev).context("this is not a ReviveOS disk")?;
    let opts = "compress=zstd:1,subvol=";
    let root = Mounted::new(dev, TARGET, "btrfs", libc::MS_NOATIME, &format!("{opts}@"))?;
    let nix = Mounted::new(
        dev,
        format!("{TARGET}/nix"),
        "btrfs",
        libc::MS_NOATIME,
        &format!("{opts}@nix"),
    )?;
    let home = Mounted::new(
        dev,
        format!("{TARGET}/home"),
        "btrfs",
        libc::MS_NOATIME,
        &format!("{opts}@home"),
    )
    .ok();
    let sys = System::new(TARGET);
    ensure!(sys.exists(), "no ReviveOS on {}", dev.display());
    let boot_id = boot_id(&fs::read_to_string(sys.root.join("etc/fstab")).unwrap_or_default());
    Ok(Installed {
        boot: None,
        _home: home,
        _nix: nix,
        _root: root,
        sys,
        id,
        dev: dev.to_owned(),
        boot_id,
    })
}

impl Installed {
    pub fn boot_partition(&self) -> Option<PathBuf> {
        let id = self.boot_id.as_ref()?;
        block_devices()
            .into_iter()
            .find(|d| fat_id(d).as_ref() == Some(id))
    }

    pub fn mount_boot(&mut self) -> Result<PathBuf> {
        let at = self.sys.root.join("boot");
        if self.boot.is_none() {
            let p = self
                .boot_partition()
                .context("the boot partition was not found")?;
            self.boot = Some(Mounted::new(p, &at, "vfat", 0, "umask=0077")?);
        }
        Ok(at)
    }
}

/// Partitions that hold a ReviveOS.
pub fn systems() -> Vec<PathBuf> {
    block_devices()
        .into_iter()
        .filter(|d| btrfs_id(d).is_some() && mount_system(d).is_ok())
        .collect()
}

/// The disk and partition number behind /dev/sda2 or /dev/nvme0n1p2.
pub fn split_partition(dev: &Path) -> Result<(String, u32)> {
    let name = dev
        .file_name()
        .context("not a partition")?
        .to_string_lossy()
        .into_owned();
    let number = attr(&name, "partition")
        .parse()
        .context("not a partition")?;
    let real = fs::canonicalize(format!("/sys/class/block/{name}"))?;
    let disk = real
        .parent()
        .and_then(Path::file_name)
        .context("not a partition")?;
    Ok((format!("/dev/{}", disk.to_string_lossy()), number))
}

/// Any drive opened to copy files from or to.
pub struct Opened(pub Mounted);

pub fn open_any(dev: &Path, at: &str, kind: &str, flags: libc::c_ulong) -> Result<Opened> {
    let opts = if kind == "vfat" || kind == "exfat" {
        "iocharset=utf8"
    } else {
        ""
    };
    Ok(Opened(Mounted::new(dev, at, kind, flags, opts)?))
}
