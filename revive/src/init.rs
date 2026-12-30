//! The first program the kernel starts. Finds the system's disk (or the rescue
//! image), and hands over to it.

use crate::modules::Modules;
use crate::sys::{self, mount};
use crate::version::System;
use crate::{activate, boot};
use anyhow::{Context, Result, bail, ensure};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileExt, symlink};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_secs(30);

fn use_console() {
    if let Ok(f) = OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/console")
    {
        for fd in 0..3 {
            // SAFETY: both descriptors are valid; dup2 replaces 0, 1 and 2.
            unsafe { libc::dup2(f.as_raw_fd(), fd) };
        }
    }
}

pub fn run() -> ! {
    let result = start();
    let Err(e) = result;
    crate::splash::stop(false);
    eprintln!("\n\x1b[1;31mReviveOS could not start:\x1b[0m {e:#}\n");
    if sys::cmdline().iter().any(|w| w == "revive.rescue") {
        eprintln!("This is the rescue system itself. Try writing the USB drive again.");
        std::thread::sleep(Duration::from_secs(3600));
    }
    crate::auto::record_failure(&format!("ReviveOS could not start: {e:#}"));
    boot::give_up();
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// The links every system expects in /dev, which the kernel does not make.
pub fn dev_links() {
    for (to, name) in [
        ("/proc/self/fd", "fd"),
        ("/proc/self/fd/0", "stdin"),
        ("/proc/self/fd/1", "stdout"),
        ("/proc/self/fd/2", "stderr"),
    ] {
        // Already there is fine.
        let _ = std::os::unix::fs::symlink(to, Path::new("/dev").join(name));
    }
}

fn start() -> Result<std::convert::Infallible> {
    mount("devtmpfs", "/dev", "devtmpfs", libc::MS_NOSUID, "mode=0755")?;
    dev_links();
    use_console();
    mount("proc", "/proc", "proc", 0, "")?;
    mount("sysfs", "/sys", "sysfs", 0, "")?;
    mount(
        "tmpfs",
        "/run",
        "tmpfs",
        libc::MS_NOSUID | libc::MS_NODEV,
        "mode=0755,size=25%",
    )?;
    let rescue_wanted = sys::cmdline().iter().any(|w| w == "revive.rescue");
    crate::splash::start(if rescue_wanted {
        "Starting Revive"
    } else {
        "Starting ReviveOS"
    });
    if rescue_wanted {
        return rescue();
    }
    let root = sys::cmdline_value("revive.root").context("no disk was given at start")?;
    let system: u32 = sys::cmdline_value("revive.system")
        .and_then(|s| s.parse().ok())
        .context("no system number was given at start")?;
    let mut m = Modules::for_running_kernel(Path::new("/"))?;
    m.load("btrfs", "")?;
    let begin = Instant::now();
    let disk = loop {
        m.coldplug();
        if let Some(d) = find_btrfs(&root) {
            break d;
        }
        ensure!(
            begin.elapsed() < WAIT,
            "the disk with ReviveOS (id {root}) was not found"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    let new = Path::new("/sysroot");
    let opts = "compress=zstd:1,subvol=";
    mount(&disk, new, "btrfs", libc::MS_NOATIME, &format!("{opts}@"))?;
    mount(
        &disk,
        new.join("nix"),
        "btrfs",
        libc::MS_NOATIME,
        &format!("{opts}@nix"),
    )?;
    let found = pick_version(&System::new(new), system)?;
    let _ = fs::remove_dir_all("/lib");
    switch_root(new)?;
    let tool = format!("/nix/revive/versions/{found}/bin/revive");
    let e = Command::new(&tool)
        .args(["activate-boot", &found.to_string()])
        .exec();
    bail!("starting {tool}: {e}")
}

/// The current version if it belongs to this boot file, else the newest that does.
fn pick_version(sys: &System, system: u32) -> Result<u32> {
    if let Ok(v) = sys.current()
        && v.system == system
    {
        return Ok(v.number);
    }
    let v = sys.list()?.into_iter().rev().find(|v| v.system == system);
    Ok(
        v.with_context(|| format!("system {system} is no longer on the disk"))?
            .number,
    )
}

/// Reads the filesystem id straight from a btrfs disk header.
pub fn btrfs_id(dev: &Path) -> Option<String> {
    let mut b = [0u8; 0x48];
    File::open(dev).ok()?.read_exact_at(&mut b, 0x10000).ok()?;
    (&b[0x40..] == b"_BHRfS_M").then(|| {
        let h: String = b[0x20..0x30].iter().map(|x| format!("{x:02x}")).collect();
        format!(
            "{}-{}-{}-{}-{}",
            &h[..8],
            &h[8..12],
            &h[12..16],
            &h[16..20],
            &h[20..]
        )
    })
}

/// All disks and partitions, as /dev paths.
pub fn block_devices() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir("/sys/class/block")
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| {
            !["loop", "ram", "zram", "fd"]
                .iter()
                .any(|p| n.starts_with(p))
        })
        .map(|n| Path::new("/dev").join(n.replace('!', "/")))
        .collect();
    v.sort();
    v
}

pub fn find_btrfs(id: &str) -> Option<PathBuf> {
    block_devices()
        .into_iter()
        .find(|d| btrfs_id(d).as_deref() == Some(id))
}

fn switch_root(new: &Path) -> Result<()> {
    for d in ["dev", "proc", "sys", "run"] {
        mount(Path::new("/").join(d), new.join(d), "", sys::MOVE, "")?;
    }
    std::env::set_current_dir(new)?;
    mount(".", "/", "", sys::MOVE, "")?;
    sys::chroot(Path::new("."))?;
    use_console();
    Ok(())
}

/// Starts the rescue system, which lives completely in memory.
fn rescue() -> Result<std::convert::Infallible> {
    let mut m = Modules::for_running_kernel(Path::new("/"))?;
    for name in ["loop", "squashfs", "overlay"] {
        m.load(name, "")?;
    }
    let image = Path::new("/rescue.sqfs");
    let dev = sys::loop_device(image, 0, 0)?;
    mount(dev, "/ro", "squashfs", sys::RDONLY, "")?;
    mount("tmpfs", "/rw", "tmpfs", 0, "mode=0755,size=75%")?;
    fs::create_dir_all("/rw/up")?;
    fs::create_dir_all("/rw/work")?;
    let new = Path::new("/sysroot");
    mount(
        "overlay",
        new,
        "overlay",
        0,
        "lowerdir=/ro,upperdir=/rw/up,workdir=/rw/work",
    )?;
    let mut tab = String::from(
        "::sysinit:/bin/revive rescue-start\n::shutdown:/bin/umount -a -r\n::ctrlaltdel:/bin/reboot\ntty1::respawn:/bin/revive rescue-menu\n",
    );
    for n in 2..=4 {
        tab += &format!("tty{n}::respawn:/bin/revive rescue-shell\n");
    }
    for c in sys::cmdline()
        .iter()
        .filter_map(|w| w.strip_prefix("console=ttyS"))
    {
        let port: String = c.chars().take_while(char::is_ascii_digit).collect();
        tab += &format!("ttyS{port}::respawn:/bin/revive rescue-shell\n");
    }
    fs::write(new.join("etc/inittab"), tab)?;
    switch_root(new)?;
    let e = Command::new("/bin/busybox").arg0("init").exec();
    bail!("starting the rescue system: {e}")
}

/// First step inside the rescue system: drivers, network and small settings.
pub fn rescue_start() -> Result<()> {
    mount("devpts", "/dev/pts", "devpts", 0, "mode=0620,ptmxmode=0666")?;
    mount("tmpfs", "/dev/shm", "tmpfs", 0, "")?;
    fs::write("/proc/sys/kernel/modprobe", "/sbin/modprobe")?;
    fs::write("/proc/sys/kernel/printk", "3")?;
    fs::write("/proc/sys/kernel/hostname", "revive")?;
    symlink("/proc/mounts", "/etc/mtab").ok();
    let mut m = Modules::for_running_kernel(Path::new("/"))?;
    let begin = Instant::now();
    // New drivers reveal new devices, so go on until things settle.
    while m.coldplug() > 0 && begin.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(200));
    }
    for extra in ["efivarfs", "btrfs", "vfat", "nls_iso8859_1", "nls_cp437"] {
        let _ = m.load(extra, "");
    }
    if Path::new("/sys/firmware/efi").exists() {
        let _ = mount("efivarfs", "/sys/firmware/efi/efivars", "efivarfs", 0, "");
    }
    let me = "/bin/revive";
    Command::new(me).arg("hotplug").spawn()?;
    sys::run("ip", &["link", "set", "lo", "up"])?;
    // Asks every wired network for an address, also ones plugged in later.
    Command::new("dhcpcd")
        .args(["-q", "-b", "--nodev", "--noarp", "--noipv4ll"])
        .spawn()?;
    Ok(())
}

/// A command line on the other screens of the rescue system.
pub fn rescue_shell() -> Result<()> {
    println!("\nRevive terminal. Run `revive` for the menu.");
    let e = Command::new("bash").arg("-l").exec();
    bail!("starting the terminal: {e}")
}

/// The kernel calls this when it wants a driver by name.
pub fn modprobe(args: &[String]) -> Result<()> {
    let mut m = Modules::for_running_kernel(Path::new("/"))?;
    for a in args.iter().filter(|a| !a.starts_with('-')) {
        m.load(a, "")?;
    }
    Ok(())
}

/// Runs as the first program of the installed system, then becomes systemd.
pub fn activate_boot(number: u32) -> ! {
    // Counted first, so that a hang in the next steps counts too.
    let finished = crate::auto::count_start(Path::new("/")).unwrap_or(true);
    let mut problem = None;
    if let Err(e) = activate::at_boot(number) {
        // Keep going: a system with a small problem beats one that does not start.
        eprintln!("revive: {e:#}");
        problem = Some(format!("{e:#}"));
    }
    if let Some(p) = problem
        && let Ok(mut f) = File::create("/run/revive-problem")
    {
        let _ = writeln!(f, "{p}");
    }
    if !finished && !boot::on_trial() {
        eprintln!("The last three starts never finished.");
        crate::auto::record_failure("the last three starts never finished");
        boot::give_up();
    }
    let systemd = "/run/current-system/systemd/lib/systemd/systemd";
    let e = Command::new(systemd).env_clear().exec();
    eprintln!("starting systemd: {e}");
    crate::auto::record_failure(&format!("systemd could not be started: {e}"));
    boot::give_up();
    std::process::exit(1)
}
