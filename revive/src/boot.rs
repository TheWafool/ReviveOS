//! Boot files. Each system version is one file holding kernel, drivers and settings,
//! so there is no shared list or config whose damage could stop the PC from starting.

use crate::bios;
use crate::modules::{Modules, module_name, read_module};
use crate::store::{self, write_atomic};
use crate::sys;
use crate::version::{System, Version};
use anyhow::{Context, Result, bail, ensure};
use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const RESCUE: &str = "revive-rescue.efi";
/// How often a new system may fail to start before the previous one is used.
const TRIES: u32 = 3;
const LOADER_GUID: &str = "4a67b082-0a4c-41cf-b6c7-440b29bb8c4f";

/// Builds the small archive the kernel unpacks into memory at start.
#[derive(Default)]
pub struct Cpio {
    data: Vec<u8>,
    dirs: BTreeSet<PathBuf>,
    inode: u32,
}

impl Cpio {
    fn entry(&mut self, name: &str, mode: u32, body: &[u8], rdev: (u32, u32)) {
        self.inode += 1;
        let nlink = if mode & 0o40000 != 0 { 2 } else { 1 };
        let head = format!(
            "070701{:08x}{mode:08x}{:08x}{:08x}{nlink:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}{:08x}",
            self.inode,
            0,
            0,
            1,
            body.len(),
            0,
            0,
            rdev.0,
            rdev.1,
            name.len() + 1,
            0
        );
        self.data.extend(head.as_bytes());
        self.data.extend(name.as_bytes());
        self.data.push(0);
        self.pad();
        self.data.extend(body);
        self.pad();
    }

    fn pad(&mut self) {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
    }

    pub fn dir(&mut self, path: &str) {
        let mut at = PathBuf::new();
        for c in Path::new(path).components() {
            at.push(c);
            if self.dirs.insert(at.clone()) {
                self.entry(&at.to_string_lossy(), 0o40755, &[], (0, 0));
            }
        }
    }

    pub fn file(&mut self, path: &str, mode: u32, body: &[u8]) {
        if let Some(p) = Path::new(path).parent() {
            self.dir(&p.to_string_lossy());
        }
        self.entry(path, 0o100000 | mode, body, (0, 0));
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.dir("dev");
        self.entry("dev/console", 0o20600, &[], (5, 1));
        self.entry("TRAILER!!!", 0, &[], (0, 0));
        self.data
    }
}

/// Drivers needed to reach the disk and a keyboard on any PC, not only this one.
fn needed_at_start(path: &str) -> bool {
    const DIRS: [&str; 18] = [
        "drivers/ata/",
        "drivers/nvme/host/",
        "drivers/scsi/",
        "drivers/message/fusion/",
        "drivers/usb/host/",
        "drivers/usb/storage/",
        "drivers/usb/common/",
        "drivers/usb/core/",
        "drivers/virtio/",
        "drivers/mmc/",
        "drivers/hv/",
        "drivers/input/serio/",
        "drivers/ufs/",
        "drivers/firmware/efi/",
        "drivers/cdrom/",
        "drivers/xen/",
        "drivers/pci/",
        "fs/efivarfs/",
    ];
    const NAMES: [&str; 13] = [
        "btrfs",
        "virtio_blk",
        "xen_blkfront",
        "atkbd",
        "hid",
        "usbhid",
        "hid_generic",
        "loop",
        "crc32c_cryptoapi",
        "hid_logitech_dj",
        "hid_logitech_hidpp",
        "hid_apple",
        "vmd",
    ];
    let path = path.strip_prefix("kernel/").unwrap_or(path);
    // Large server controllers would double the size for hardware nobody has at home.
    const NOT: [&str; 12] = [
        "scsi/lpfc",
        "scsi/qla",
        "scsi/bfa",
        "scsi/be2iscsi",
        "scsi/bnx2",
        "scsi/cxgbi",
        "scsi/csiostor",
        "scsi/qedf",
        "scsi/qedi",
        "scsi/fnic",
        "scsi/snic",
        "scsi/elx",
    ];
    (DIRS.iter().any(|d| path.starts_with(d)) || NAMES.contains(&module_name(path).as_str()))
        && !NOT.iter().any(|n| path.contains(n))
}

/// Adds drivers, uncompressed, so that the archive as a whole compresses better.
pub fn add_modules(
    cpio: &mut Cpio,
    dir: &Path,
    release: &str,
    names: &HashSet<String>,
) -> Result<()> {
    let m = Modules::open(dir)?;
    let base = format!("lib/modules/{release}");
    let mut sorted: Vec<_> = m.names().filter(|(n, _)| names.contains(*n)).collect();
    sorted.sort();
    for (_, file) in sorted {
        let plain = file.trim_end_matches(".xz");
        cpio.file(
            &format!("{base}/{plain}"),
            0o644,
            &read_module(&dir.join(file))?,
        );
    }
    for (name, text) in module_lists(dir, names)? {
        cpio.file(&format!("{base}/{name}"), 0o644, text.as_bytes());
    }
    Ok(())
}

/// The kernel's driver lists, cut down to `names` and without the .xz endings.
pub fn module_lists(dir: &Path, names: &HashSet<String>) -> Result<Vec<(&'static str, String)>> {
    let read = |f: &str| fs::read_to_string(dir.join(f)).with_context(|| format!("reading {f}"));
    let keep = |n: &str| names.contains(&n.replace('-', "_"));
    let mut dep = String::new();
    for l in read("modules.dep")?.lines() {
        if l.split(':')
            .next()
            .is_some_and(|f| names.contains(&module_name(f)))
        {
            dep += &l.replace(".ko.xz", ".ko");
            dep.push('\n');
        }
    }
    let pick = |f: &str, at: usize| -> Result<String> {
        Ok(read(f)?
            .lines()
            .filter(|l| l.split_whitespace().nth(at).is_some_and(keep))
            .map(|l| format!("{l}\n"))
            .collect())
    };
    Ok(vec![
        ("modules.dep", dep),
        ("modules.alias", pick("modules.alias", 2)?),
        ("modules.softdep", pick("modules.softdep", 1)?),
    ])
}

/// The release name, such as 7.3.11, of a kernel's driver package.
pub fn release_of(modules: &Path) -> Result<String> {
    let dir = modules.join("lib/modules");
    let e = fs::read_dir(&dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .next()
        .context("the kernel has no drivers")??;
    Ok(e.file_name().to_string_lossy().into_owned())
}

fn build_initrd(sys: &System, v: &Version) -> Result<Vec<u8>> {
    let at = |p: &str| -> Result<PathBuf> {
        let r = sys
            .real(Path::new(p))
            .with_context(|| format!("{p} is missing"))?;
        Ok(sys.root.join(r.strip_prefix("/").unwrap_or(&r)))
    };
    let modules = at(&v.base.modules)?;
    let release = release_of(&modules)?;
    let dir = modules.join("lib/modules").join(&release);
    let all = Modules::open(&dir)?;
    let mut names = HashSet::new();
    for (n, _) in all.names().filter(|(_, f)| needed_at_start(f)) {
        names.extend(all.with_needs(n));
    }
    let mut cpio = Cpio::default();
    for d in ["proc", "sys", "run", "sysroot", "tmp"] {
        cpio.dir(d);
    }
    let tool = fs::read(sys.dir(v.number).join("bin/revive"))?;
    cpio.file("init", 0o755, &tool);
    cpio.dir("sbin");
    cpio.file("sbin/modprobe", 0o755, &tool);
    add_modules(&mut cpio, &dir, &release, &names)?;
    Ok(zstd::encode_all(cpio.finish().as_slice(), 12)?)
}

pub struct Sections<'a> {
    pub os_release: &'a str,
    pub cmdline: &'a str,
    pub release: &'a str,
    pub kernel: &'a [u8],
    pub initrd: &'a [u8],
}

/// Joins systemd's boot stub, kernel, start archive and settings into one program
/// the PC's firmware can start directly.
pub fn unified(stub: &[u8], s: &Sections) -> Result<Vec<u8>> {
    let u16_at = |o: usize| -> Result<usize> {
        let b = stub.get(o..o + 2).context("the boot stub is damaged")?;
        Ok(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let u32_at = |b: &[u8], o: usize| -> Result<usize> {
        let b = b.get(o..o + 4).context("the boot stub is damaged")?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    let pe = u32_at(stub, 0x3c)?;
    ensure!(
        stub.get(pe..pe + 4) == Some(b"PE\0\0"),
        "the boot stub is damaged"
    );
    let count = u16_at(pe + 6)?;
    let opt = pe + 24;
    let table = opt + u16_at(pe + 20)?;
    let mem_align = u32_at(stub, opt + 32)?;
    let file_align = u32_at(stub, opt + 36)?;
    let headers = u32_at(stub, opt + 60)?;
    ensure!(
        mem_align.is_power_of_two() && file_align.is_power_of_two(),
        "the boot stub is damaged"
    );
    let parts: [(&[u8; 8], &[u8]); 5] = [
        (b".osrel\0\0", s.os_release.as_bytes()),
        (b".cmdline", s.cmdline.as_bytes()),
        (b".uname\0\0", s.release.as_bytes()),
        (b".initrd\0", s.initrd),
        (b".linux\0\0", s.kernel),
    ];
    ensure!(
        table + (count + parts.len()) * 40 <= headers,
        "the boot stub has no room for more sections"
    );
    let mut end = 0;
    for i in 0..count {
        let h = table + i * 40;
        end = end.max(u32_at(stub, h + 12)? + u32_at(stub, h + 8)?);
    }
    let mut out = stub.to_vec();
    out.resize(out.len().next_multiple_of(file_align), 0);
    let mut added = 0;
    for (i, (name, body)) in parts.iter().enumerate() {
        let mem = end.next_multiple_of(mem_align);
        let raw = body.len().next_multiple_of(file_align);
        let h = table + (count + i) * 40;
        let mut head = [0u8; 40];
        head[..8].copy_from_slice(*name);
        for (at, value) in [
            (8, body.len()),
            (12, mem),
            (16, raw),
            (20, out.len()),
            (36, 0x4000_0040),
        ] {
            head[at..at + 4].copy_from_slice(&u32::try_from(value)?.to_le_bytes());
        }
        out[h..h + 40].copy_from_slice(&head);
        out.extend_from_slice(body);
        out.resize(out.len().next_multiple_of(file_align), 0);
        end = mem + body.len();
        added += raw;
    }
    let image = u32::try_from(end.next_multiple_of(mem_align))?;
    let data = u32::try_from(u32_at(stub, opt + 8)? + added)?;
    out[pe + 6..pe + 8].copy_from_slice(&u16::try_from(count + parts.len())?.to_le_bytes());
    out[opt + 8..opt + 12].copy_from_slice(&data.to_le_bytes());
    out[opt + 56..opt + 60].copy_from_slice(&image.to_le_bytes());
    out[opt + 64..opt + 68].fill(0);
    Ok(out)
}

/// Writes a boot file under a temporary name, reads it back from the disk and only
/// then gives it its real name. An existing good file is never overwritten in place.
pub fn place(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    fs::create_dir_all(dir)?;
    let free = store::free_space(dir)?;
    ensure!(
        free > data.len() as u64 + (8 << 20),
        "the boot partition is full: {} free, {} needed",
        crate::ui::size(free),
        crate::ui::size(data.len() as u64)
    );
    let tmp = dir.join(format!("{name}.new"));
    let mut f = File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    store::sync(dir)?;
    drop_cache(&tmp)?;
    if fs::read(&tmp)? != data {
        let _ = fs::remove_file(&tmp);
        bail!("the boot partition does not store data correctly");
    }
    fs::rename(&tmp, dir.join(name))?;
    store::sync(dir)
}

/// Makes the next read come from the disk instead of memory.
fn drop_cache(path: &Path) -> Result<()> {
    use std::os::fd::AsRawFd;
    let f = File::open(path)?;
    // SAFETY: the descriptor is open; this is only advice to the kernel.
    unsafe { libc::posix_fadvise(f.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
    Ok(())
}

/// The number in "revive-12.efi" or "revive-12+3-0.efi".
pub fn system_of(file: &str) -> Option<u32> {
    let mid = file.strip_prefix("revive-")?.strip_suffix(".efi")?;
    mid.split('+').next()?.parse().ok()
}

fn boot_files(esp: &Path) -> Vec<(u32, String)> {
    let mut v: Vec<(u32, String)> = fs::read_dir(esp.join("EFI/Linux"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            Some((system_of(&n)?, n))
        })
        .collect();
    v.sort();
    v
}

pub struct Boot<'a> {
    pub sys: &'a System,
    pub esp: PathBuf,
    pub root_uuid: String,
}

impl Boot<'_> {
    /// Makes the boot file for a version. `tested` skips the trial starts.
    pub fn write(&self, v: &Version, tested: bool) -> Result<()> {
        let at = |p: &str| -> Result<Vec<u8>> {
            let r = self
                .sys
                .real(Path::new(p))
                .with_context(|| format!("{p} is missing"))?;
            let p = self.sys.root.join(r.strip_prefix("/").unwrap_or(&r));
            fs::read(&p).with_context(|| format!("reading {}", p.display()))
        };
        let stub = at(&format!(
            "{}/lib/systemd/boot/efi/linuxx64.efi.stub",
            v.base.systemd
        ))?;
        let kernel = at(&format!("{}/bzImage", v.base.kernel))?;
        let modules = self.sys.root.join(v.base.modules.trim_start_matches('/'));
        let release = release_of(&modules)?;
        let extra =
            fs::read_to_string(self.sys.root.join("etc/revive/kernel-options")).unwrap_or_default();
        let cmdline = format!(
            "revive.root={} revive.system={} quiet loglevel=3 panic=15 {}",
            self.root_uuid,
            v.system,
            extra.trim()
        );
        let os = format!(
            "ID=revive\nIMAGE_ID=revive\nIMAGE_VERSION={0}\nVERSION_ID={0}\nPRETTY_NAME=\"ReviveOS\"\nVERSION=\"{0} (Linux {release})\"\n",
            v.system
        );
        let data = unified(
            &stub,
            &Sections {
                os_release: &os,
                cmdline: cmdline.trim(),
                release: &release,
                kernel: &kernel,
                initrd: &build_initrd(self.sys, v)?,
            },
        )?;
        let dir = self.esp.join("EFI/Linux");
        // UEFI PCs count trial starts in the name, others in a file of their own.
        let name = if tested || bios::mode() {
            format!("revive-{}.efi", v.system)
        } else {
            format!("revive-{}+{TRIES}.efi", v.system)
        };
        self.make_room(v.system, data.len() as u64)?;
        bios::forget(&dir, &name)?;
        place(&dir, &name, &data)?;
        if bios::mode() {
            bios::announce(&dir, &name, &data, (!tested).then_some(TRIES))?;
        }
        for (n, old) in boot_files(&self.esp) {
            if n == v.system && old != name {
                fs::remove_file(dir.join(old))?;
            }
        }
        store::sync(&dir)
    }

    /// Drops boot files whose system is gone, then the oldest ones if space is short.
    /// Never drops the running system or the newest other one.
    fn make_room(&self, new: u32, need: u64) -> Result<()> {
        let dir = self.esp.join("EFI/Linux");
        let known: HashSet<u32> = self
            .sys
            .list()
            .unwrap_or_default()
            .iter()
            .map(|v| v.system)
            .collect();
        let running = sys::cmdline_value("revive.system").and_then(|s| s.parse().ok());
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if e.file_name().to_string_lossy().ends_with(".new") {
                fs::remove_file(e.path())?;
            }
        }
        let files = boot_files(&self.esp);
        let others: Vec<u32> = files.iter().map(|f| f.0).filter(|n| *n != new).collect();
        let fallback = others.iter().max().copied();
        for (n, name) in files {
            if n == new || Some(n) == running || Some(n) == fallback {
                continue;
            }
            if !known.contains(&n) || store::free_space(&self.esp)? < need + (64 << 20) {
                bios::forget(&dir, &name)?;
                fs::remove_file(dir.join(name))?;
            }
        }
        Ok(())
    }

    /// Installs the boot menu program in both places firmware looks.
    pub fn install_menu(&self, program: &[u8]) -> Result<()> {
        let same = |p: &Path| fs::read(p).is_ok_and(|d| d == program);
        for (dir, name) in [
            ("EFI/systemd", "systemd-bootx64.efi"),
            ("EFI/BOOT", "BOOTX64.EFI"),
        ] {
            let dir = self.esp.join(dir);
            if !same(&dir.join(name)) {
                place(&dir, name, program)?;
            }
        }
        // Optional comfort settings. The menu works without this file.
        write_atomic(
            &self.esp.join("loader/loader.conf"),
            b"timeout 3\nconsole-mode keep\neditor no\n",
        )
    }

    pub fn install_rescue(&self, image: &[u8]) -> Result<()> {
        let dir = self.esp.join("EFI/Linux");
        bios::forget(&dir, RESCUE)?;
        place(&dir, RESCUE, image)?;
        if bios::mode() {
            bios::announce(&dir, RESCUE, image, None)?;
        }
        Ok(())
    }
}

/// True while a new system has not proven yet that it starts. The boot menu counts its
/// attempts and goes back to the last good system after three, so just restarting is right.
pub fn on_trial() -> bool {
    let dir = Path::new("/sys/firmware/efi/efivars");
    let _ = fs::read_dir(dir).map(|mut d| {
        if d.next().is_none() {
            let _ = sys::mount("efivarfs", dir, "efivarfs", 0, "");
        }
    });
    let counted = dir.join(format!("LoaderBootCountPath-{LOADER_GUID}"));
    (bios::on_trial() || counted.exists()) && !Path::new("/run/revive-started").exists()
}

/// What to do when the system cannot start: the previous system or the rescue system.
pub fn give_up() {
    crate::splash::stop(false);
    // While a repair is being tested, the rescue system wants to know that it failed.
    let wait = if on_trial() && !crate::auto::pending() {
        eprintln!("This new system is not working. Restarting to go back to the last good one.");
        4
    } else {
        match next_start(RESCUE) {
            Ok(()) => eprintln!("Starting the Revive rescue system in 10 seconds."),
            Err(e) => {
                eprintln!("Restarting in 10 seconds. Choose Revive in the boot menu. ({e:#})")
            }
        }
        10
    };
    std::thread::sleep(std::time::Duration::from_secs(wait));
    let _ = sys::reboot(false);
}

/// Asks the boot menu to start one entry once, at the next start.
pub fn next_start(entry: &str) -> Result<()> {
    if bios::mode() {
        return bios::next_start(entry);
    }
    let dir = Path::new("/sys/firmware/efi/efivars");
    if fs::read_dir(dir)?.next().is_none() {
        sys::mount("efivarfs", dir, "efivarfs", 0, "")?;
    }
    let mut data = vec![7, 0, 0, 0];
    data.extend(entry.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
    fs::write(dir.join(format!("LoaderEntryOneShot-{LOADER_GUID}")), data)
        .context("saving the choice in firmware")
}

/// Makes the PC start from its own disk next time, even with the USB drive still in.
pub fn start_disk_next() {
    let list = sys::run("efibootmgr", &[]).unwrap_or_default();
    let ours = list.lines().find(|l| l.contains("ReviveOS"));
    if let Some(id) = ours.and_then(|l| l.strip_prefix("Boot")?.get(..4)) {
        let _ = sys::run("efibootmgr", &["-q", "-n", id]);
    }
}

/// Adds "ReviveOS" to the firmware's own boot list. Not fatal: BOOTX64.EFI also works.
pub fn register(disk: &str, partition: u32) -> Result<()> {
    let list = sys::run("efibootmgr", &[])?;
    for l in list.lines().filter(|l| l.contains("ReviveOS")) {
        if let Some(id) = l.strip_prefix("Boot").and_then(|l| l.get(..4)) {
            sys::run("efibootmgr", &["-q", "-b", id, "-B"])?;
        }
    }
    sys::run(
        "efibootmgr",
        &[
            "-q",
            "-c",
            "-d",
            disk,
            "-p",
            &partition.to_string(),
            "-L",
            "ReviveOS",
            "-l",
            "\\EFI\\systemd\\systemd-bootx64.efi",
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boot_file_names() {
        assert_eq!(system_of("revive-12.efi"), Some(12));
        assert_eq!(system_of("revive-12+3.efi"), Some(12));
        assert_eq!(system_of("revive-12+2-1.efi"), Some(12));
        assert_eq!(system_of(RESCUE), None);
    }

    #[test]
    fn start_archive_is_well_formed() {
        let mut c = Cpio::default();
        c.file("a/b", 0o755, b"hello");
        let d = c.finish();
        assert_eq!(d.len() % 4, 0);
        let text = String::from_utf8_lossy(&d);
        assert_eq!(text.matches("070701").count(), 5);
        assert!(text.contains("TRAILER!!!"));
    }

    #[test]
    fn damaged_stub_is_refused() {
        let s = Sections {
            os_release: "",
            cmdline: "",
            release: "",
            kernel: b"",
            initrd: b"",
        };
        assert!(unified(b"MZ", &s).is_err());
        assert!(unified(&[0; 512], &s).is_err());
    }
}
