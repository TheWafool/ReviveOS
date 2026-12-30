//! Thin, checked wrappers around the few kernel calls we need.

use anyhow::{Context, Result, bail, ensure};
use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn c(s: impl AsRef<std::ffi::OsStr>) -> Result<CString> {
    Ok(CString::new(s.as_ref().as_encoded_bytes())?)
}

pub const RDONLY: libc::c_ulong = libc::MS_RDONLY;
pub const MOVE: libc::c_ulong = libc::MS_MOVE;
pub const BIND: libc::c_ulong = libc::MS_BIND | libc::MS_REC;

pub fn mount(
    from: impl AsRef<Path>,
    to: impl AsRef<Path>,
    kind: &str,
    flags: libc::c_ulong,
    opts: &str,
) -> Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    fs::create_dir_all(to).with_context(|| format!("creating {}", to.display()))?;
    let (f, t, k, o) = (c(from)?, c(to)?, c(kind)?, c(opts)?);
    // SAFETY: all four strings are valid and outlive the call.
    let rc = unsafe { libc::mount(f.as_ptr(), t.as_ptr(), k.as_ptr(), flags, o.as_ptr().cast()) };
    ensure!(
        rc == 0,
        "mounting {} on {}: {}",
        from.display(),
        to.display(),
        io::Error::last_os_error()
    );
    Ok(())
}

pub fn unmount(path: &Path) -> Result<()> {
    let p = c(path)?;
    // SAFETY: `p` is a valid C string.
    let rc = unsafe { libc::umount2(p.as_ptr(), 0) };
    ensure!(
        rc == 0,
        "unmounting {}: {}",
        path.display(),
        io::Error::last_os_error()
    );
    Ok(())
}

/// Mounts something until this value goes away.
pub struct Mounted(pub PathBuf);

impl Mounted {
    pub fn new(
        from: impl AsRef<Path>,
        to: impl Into<PathBuf>,
        kind: &str,
        flags: libc::c_ulong,
        opts: &str,
    ) -> Result<Self> {
        let to = to.into();
        mount(from, &to, kind, flags, opts)?;
        Ok(Self(to))
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        let Ok(p) = c(&self.0) else { return };
        // SAFETY: `p` is a valid C string. Lazy, so a busy file cannot block shutdown.
        unsafe {
            libc::sync();
            if libc::umount2(p.as_ptr(), 0) != 0 {
                libc::umount2(p.as_ptr(), libc::MNT_DETACH);
            }
        }
    }
}

pub fn chroot(path: &Path) -> Result<()> {
    std::os::unix::fs::chroot(path).with_context(|| format!("entering {}", path.display()))?;
    std::env::set_current_dir("/")?;
    Ok(())
}

pub fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

pub fn reboot(off: bool) -> Result<()> {
    let how = if off {
        libc::RB_POWER_OFF
    } else {
        libc::RB_AUTOBOOT
    };
    // SAFETY: sync and reboot take no pointers.
    unsafe {
        libc::sync();
        libc::reboot(how);
    }
    bail!("restarting: {}", io::Error::last_os_error())
}

/// Loads a driver from memory. Already loaded counts as success.
pub fn load_module(data: &[u8], options: &str) -> Result<()> {
    let opts = c(options)?;
    // SAFETY: the pointer and length describe `data`, and `opts` is a valid C string.
    let rc = unsafe {
        libc::syscall(
            libc::SYS_init_module,
            data.as_ptr(),
            data.len(),
            opts.as_ptr(),
        )
    };
    let err = io::Error::last_os_error();
    ensure!(rc == 0 || err.raw_os_error() == Some(libc::EEXIST), "{err}");
    Ok(())
}

/// Presents part of a file as a disk. It frees itself when unmounted.
pub fn loop_device(file: &Path, offset: u64, size: u64) -> Result<PathBuf> {
    const LOOP_CTL_GET_FREE: libc::c_ulong = 0x4C82;
    const LOOP_CONFIGURE: libc::c_ulong = 0x4C0A;
    const LO_READ_ONLY: u32 = 1;
    const LO_AUTOCLEAR: u32 = 4;
    #[repr(C)]
    struct Info {
        device: u64,
        inode: u64,
        rdevice: u64,
        offset: u64,
        sizelimit: u64,
        number: u32,
        encrypt_type: u32,
        encrypt_key_size: u32,
        flags: u32,
        file_name: [u8; 64],
        crypt_name: [u8; 64],
        encrypt_key: [u8; 32],
        init: [u64; 2],
    }
    #[repr(C)]
    struct Config {
        fd: u32,
        block_size: u32,
        info: Info,
        reserved: [u64; 8],
    }
    let ctl = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/loop-control")?;
    // SAFETY: this request takes no argument.
    let n = unsafe { libc::ioctl(ctl.as_raw_fd(), LOOP_CTL_GET_FREE as _) };
    ensure!(
        n >= 0,
        "no free loop device: {}",
        io::Error::last_os_error()
    );
    let dev = PathBuf::from(format!("/dev/loop{n}"));
    let backing = File::open(file)?;
    let d = File::open(&dev)?;
    // SAFETY: the struct is plain numbers, so all zeroes is valid.
    let mut cfg: Config = unsafe { std::mem::zeroed() };
    cfg.fd = backing.as_raw_fd() as u32;
    cfg.info.offset = offset;
    cfg.info.sizelimit = size;
    cfg.info.flags = LO_READ_ONLY | LO_AUTOCLEAR;
    // SAFETY: `cfg` matches the kernel's struct loop_config and outlives the call.
    let rc = unsafe { libc::ioctl(d.as_raw_fd(), LOOP_CONFIGURE as _, &cfg) };
    ensure!(
        rc == 0,
        "setting up {}: {}",
        dev.display(),
        io::Error::last_os_error()
    );
    // The last closer frees an auto-clear device, so stay open until it is mounted.
    std::mem::forget(d);
    Ok(dev)
}

/// A socket that hears about devices being plugged in.
pub fn uevents() -> Result<File> {
    // SAFETY: plain socket call; the result is checked.
    let fd = unsafe {
        libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_DGRAM | libc::SOCK_CLOEXEC,
            libc::NETLINK_KOBJECT_UEVENT,
        )
    };
    ensure!(
        fd >= 0,
        "listening for devices: {}",
        io::Error::last_os_error()
    );
    // SAFETY: we just created `fd` and nobody else owns it.
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: all zeroes is a valid sockaddr_nl.
    let mut a: libc::sockaddr_nl = unsafe { std::mem::zeroed() };
    a.nl_family = libc::AF_NETLINK as u16;
    a.nl_groups = 1;
    let len = std::mem::size_of_val(&a) as u32;
    // SAFETY: `a` is a valid address of length `len`.
    let rc = unsafe { libc::bind(fd.as_raw_fd(), (&raw const a).cast(), len) };
    ensure!(
        rc == 0,
        "listening for devices: {}",
        io::Error::last_os_error()
    );
    Ok(File::from(fd))
}

pub fn set_clock(seconds: u64) {
    let t = libc::timespec {
        tv_sec: seconds as i64,
        tv_nsec: 0,
    };
    // SAFETY: `t` is valid for the call.
    unsafe { libc::clock_settime(libc::CLOCK_REALTIME, &t) };
}

/// Runs a program and fails with what it printed if it fails.
pub fn run(program: &str, args: &[&str]) -> Result<String> {
    feed(program, args, "")
}

pub fn feed(program: &str, args: &[&str], input: &str) -> Result<String> {
    use std::io::Write;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("starting {program}"))?;
    if let Some(mut i) = child.stdin.take() {
        // A program that ignores its input may close it early. That is fine.
        let _ = i.write_all(input.as_bytes());
    }
    let out = child.wait_with_output()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!(
            "{program} {}: {}{}",
            args.join(" "),
            err.trim(),
            text.trim()
        );
    }
    Ok(text)
}

pub fn cmdline() -> Vec<String> {
    fs::read_to_string("/proc/cmdline")
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_owned)
        .collect()
}

pub fn cmdline_value(key: &str) -> Option<String> {
    cmdline()
        .into_iter()
        .rev()
        .find_map(|w| Some(w.strip_prefix(key)?.strip_prefix('=')?.to_owned()))
}
