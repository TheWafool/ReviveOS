//! Keeps the desktop alive when programs use too much memory.
//!
//! The desktop's memory is reserved. If the PC still stalls, apps in the background are
//! squeezed, then the greediest one is paused; the app in use comes last. The choke key
//! (Pause, or Super+Escape) works even when the screen is stuck, because this program
//! reads the keyboards itself: once pauses every app, twice ends the greedy ones, holding
//! it for two seconds ends every app.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const GROUPS: &str = "/sys/fs/cgroup";
const DIR: &str = "/run/revive";
const SOCKET: &str = "/run/revive/guard.sock";
const STATE: &str = "/run/revive/choke.json";
const MB: u64 = 1 << 20;
/// Part of the time that everything waited for memory. Above this the PC feels stuck.
const STALLED: f64 = 0.10;
const CALM: f64 = 0.01;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct App {
    /// Folder of its control group, below /sys/fs/cgroup.
    pub id: String,
    pub name: String,
    pub user: u32,
    pub mb: u64,
    pub paused: bool,
    pub focused: bool,
}

#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub note: String,
    /// The user pressed the choke key and has to decide.
    pub asking: bool,
    pub paused: Vec<App>,
}

#[derive(Debug, PartialEq)]
enum Step {
    Wait,
    Squeeze,
    Pause(String),
    End(String),
}

/// What to do after the PC has been stalled for `stalled` seconds. `since` is the time since
/// the last step, `full` means that memory and swap are both used up.
fn decide(apps: &[App], total_mb: u64, stalled: f64, since: f64, full: bool) -> Step {
    if stalled < 0.5 {
        return Step::Wait;
    }
    let big = |a: &&App| a.mb * 20 >= total_mb;
    let running = || apps.iter().filter(|a| !a.paused).filter(big);
    let largest = |focused: bool| {
        running()
            .filter(|a| a.focused == focused)
            .max_by_key(|a| a.mb)
    };
    if full && since >= 2.0 {
        // Pausing frees nothing when there is no room left to move memory to.
        let worst = apps
            .iter()
            .filter(big)
            .max_by_key(|a| (!a.focused, a.paused, a.mb));
        if let Some(a) = worst {
            return Step::End(a.id.clone());
        }
    }
    if stalled < 1.0 {
        return Step::Squeeze;
    }
    if since < 1.5 {
        return Step::Wait;
    }
    if let Some(a) = largest(false) {
        return Step::Pause(a.id.clone());
    }
    match largest(true) {
        Some(a) if stalled >= 4.0 => Step::Pause(a.id.clone()),
        _ => Step::Wait,
    }
}

/// The apps the second press of the choke key ends: everything that uses a fifth of the
/// memory, or at least the largest one.
fn greedy(apps: &[App], total_mb: u64) -> Vec<String> {
    let mut out: Vec<String> = apps
        .iter()
        .filter(|a| a.mb * 5 >= total_mb)
        .map(|a| a.id.clone())
        .collect();
    if out.is_empty()
        && let Some(a) = apps.iter().max_by_key(|a| a.mb)
    {
        out.push(a.id.clone());
    }
    out
}

/// `app-org.gnome.Builder-1234.scope` is shown as `org.gnome.Builder`.
fn app_name(unit: &str) -> String {
    let u = unit
        .trim_end_matches(".scope")
        .trim_end_matches(".service")
        .trim_start_matches("app-");
    let u = u.split('@').next().unwrap_or(u);
    let name = match u.rsplit_once('-') {
        Some((a, b)) if !a.is_empty() && b.chars().all(|c| c.is_ascii_hexdigit()) => a,
        _ => u,
    };
    name.replace("\\x2d", "-")
}

fn number(path: &Path) -> u64 {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| t.trim().parse().ok())
        .unwrap_or(0)
}

/// A value from a file of "name value" lines, such as /proc/meminfo, in its own unit.
fn field(text: &str, name: &str) -> u64 {
    text.lines()
        .filter_map(|l| l.split_once([' ', ':']))
        .find(|(n, _)| *n == name)
        .and_then(|(_, v)| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .collect()
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The folders of all users who are logged in, with their number.
fn users() -> Vec<(u32, PathBuf)> {
    folders(&Path::new(GROUPS).join("user.slice"))
        .into_iter()
        .filter_map(|p| {
            let id = file_name(&p);
            let id = id.strip_prefix("user-")?.strip_suffix(".slice")?;
            Some((id.parse().ok()?, p))
        })
        .collect()
}

fn apps() -> Vec<App> {
    let mut out = Vec::new();
    for (user, dir) in users() {
        let focus =
            fs::read_to_string(format!("/run/user/{user}/revive-focus")).unwrap_or_default();
        let focus = focus.trim();
        for g in folders(&dir.join(format!("user@{user}.service/app.slice"))) {
            let unit = file_name(&g);
            // Services of the desktop, such as sound, are not apps.
            if !unit.starts_with("app-") {
                continue;
            }
            let name = app_name(&unit);
            let mb =
                (number(&g.join("memory.current")) + number(&g.join("memory.swap.current"))) / MB;
            out.push(App {
                id: g
                    .strip_prefix(GROUPS)
                    .unwrap_or(&g)
                    .to_string_lossy()
                    .into_owned(),
                focused: !focus.is_empty() && name.eq_ignore_ascii_case(focus),
                name,
                user,
                mb,
                paused: number(&g.join("cgroup.freeze")) == 1,
            });
        }
    }
    out
}

fn group(id: &str) -> PathBuf {
    Path::new(GROUPS).join(id)
}

fn pause(id: &str, on: bool) -> Result<()> {
    fs::write(group(id).join("cgroup.freeze"), if on { "1" } else { "0" })
        .with_context(|| format!("pausing {id}"))
}

fn end(id: &str) -> Result<()> {
    // A paused program could not end by itself.
    fs::write(group(id).join("cgroup.kill"), "1").with_context(|| format!("ending {id}"))
}

/// Moves memory of an app to compressed swap. Takes seconds, so it runs on its own.
fn squeeze(id: &str, mb: u64) {
    let file = group(id).join("memory.reclaim");
    std::thread::spawn(move || {
        for _ in 0..mb.div_ceil(64) {
            if fs::write(&file, "64M").is_err() {
                break;
            }
        }
    });
}

/// Reserves memory, processor and disk time for the window manager and taskbar.
fn reserve(total_mb: u64) {
    let mut all = 0;
    for (_, dir) in users() {
        let mut here = 0;
        for g in folders(&dir) {
            if !file_name(&g).starts_with("session-") || !runs_desktop(&g) {
                continue;
            }
            let now = number(&g.join("memory.current")) / MB;
            let most = (total_mb * 15 / 100).min(1024);
            let mb = (now * 5 / 4).clamp(256.min(most), most);
            here += mb;
            let _ = fs::write(g.join("memory.min"), (mb * MB).to_string());
            let _ = fs::write(g.join("cpu.weight"), "1000");
            let _ = fs::write(g.join("io.weight"), "default 1000");
        }
        if here > 0 {
            let _ = fs::write(dir.join("memory.min"), (here * MB).to_string());
        }
        all += here;
    }
    if all > 0 {
        let to = Path::new(GROUPS).join("user.slice/memory.min");
        let _ = fs::write(to, (all * MB).to_string());
    }
}

fn runs_desktop(g: &Path) -> bool {
    let pids = fs::read_to_string(g.join("cgroup.procs")).unwrap_or_default();
    pids.lines()
        .any(|p| fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.trim() == "labwc"))
}

/// Swap in compressed memory, as large as the memory itself.
fn compressed_swap(total_mb: u64) -> Result<()> {
    if fs::read_to_string("/proc/swaps")?.contains("zram") {
        return Ok(());
    }
    let sw = "/run/current-system/sw/bin";
    crate::sys::run(&format!("{sw}/modprobe"), &["zram"])?;
    let dir = Path::new("/sys/block/zram0");
    let _ = fs::write(dir.join("comp_algorithm"), "zstd");
    let mb = total_mb.min(16 * 1024);
    fs::write(dir.join("disksize"), format!("{mb}M")).context("sizing the compressed swap")?;
    crate::sys::run(&format!("{sw}/mkswap"), &["/dev/zram0"])?;
    crate::sys::run(&format!("{sw}/swapon"), &["-p", "100", "/dev/zram0"])?;
    // Compressed memory is much faster than the disk, so use it early and page by page.
    fs::write("/proc/sys/vm/swappiness", "150")?;
    fs::write("/proc/sys/vm/page-cluster", "0")?;
    Ok(())
}

struct Keys {
    boards: HashMap<PathBuf, File>,
    looked: Option<Instant>,
    super_down: bool,
    down_since: Option<Instant>,
}

#[derive(Debug, PartialEq)]
enum Press {
    None,
    Short,
    Long,
}

impl Keys {
    /// Opens keyboards that were plugged in since the last look.
    fn look(&mut self) {
        if self.looked.is_some_and(|t| t.elapsed().as_secs() < 5) {
            return;
        }
        self.looked = Some(Instant::now());
        for e in fs::read_dir("/dev/input").into_iter().flatten().flatten() {
            let path = e.path();
            if !file_name(&path).starts_with("event") || self.boards.contains_key(&path) {
                continue;
            }
            let file = File::options()
                .read(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
                .open(&path);
            if let Ok(f) = file {
                self.boards.insert(path, f);
            }
        }
    }

    fn read(&mut self) -> Press {
        let mut events = Vec::new();
        self.boards.retain(|_, f| {
            let mut buf = [0u8; 24 * 64];
            loop {
                match f.read(&mut buf) {
                    Ok(0) => return false,
                    Ok(n) => events.extend(buf[..n].as_chunks::<24>().0.iter().map(|e| {
                        let two = |i: usize| u16::from_ne_bytes([e[i], e[i + 1]]);
                        let value = i32::from_ne_bytes([e[20], e[21], e[22], e[23]]);
                        (two(16), two(18), value)
                    })),
                    Err(e) => return e.kind() == std::io::ErrorKind::WouldBlock,
                }
            }
        });
        let mut out = Press::None;
        for (kind, code, value) in events {
            if kind != 1 {
                continue;
            }
            match code {
                125 | 126 => self.super_down = value != 0,
                119 | 1 if value == 1 && (code == 119 || self.super_down) => {
                    self.down_since = Some(Instant::now());
                }
                119 | 1 if value == 0 && self.down_since.take().is_some() => out = Press::Short,
                _ => {}
            }
        }
        if self
            .down_since
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(2))
        {
            self.down_since = None;
            out = Press::Long;
        }
        out
    }
}

struct Guard {
    total_mb: u64,
    state: State,
    /// Apps this program paused, and how often.
    ours: HashMap<String, u32>,
    stalled: Option<Instant>,
    calm: Instant,
    step: Instant,
    squeezed: Option<Instant>,
}

impl Guard {
    fn show(&mut self, note: &str, asking: bool) {
        let paused = apps().into_iter().filter(|a| a.paused).collect();
        let new = State {
            note: note.to_owned(),
            asking,
            paused,
        };
        if new != self.state {
            self.state = new;
            if let Ok(t) = serde_json::to_vec(&self.state) {
                let _ = crate::store::write_atomic(Path::new(STATE), &t);
                let _ = fs::set_permissions(STATE, fs::Permissions::from_mode(0o644));
            }
        }
    }

    fn stop(&mut self, a: &App, why: &str) {
        if pause(&a.id, true).is_ok() {
            eprintln!("paused {} ({} MB): {why}", a.name, a.mb);
            *self.ours.entry(a.id.clone()).or_default() += 1;
            squeeze(&a.id, a.mb * 3 / 4);
        }
    }

    fn act(&mut self, share: f64) {
        let now = Instant::now();
        if share < STALLED {
            if share > CALM {
                self.calm = now;
            }
            if now.duration_since(self.calm) > Duration::from_secs(1) {
                self.stalled = None;
            }
            self.go_on();
            return;
        }
        self.calm = now;
        let stalled = now.duration_since(*self.stalled.get_or_insert(now));
        let apps = apps();
        let info = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let free = field(&info, "MemAvailable") + field(&info, "SwapFree");
        let full = free / 1024 * 100 < self.total_mb * 3;
        let since = now.duration_since(self.step).as_secs_f64();
        let find = |id: &str| apps.iter().find(|a| a.id == id).cloned();
        match decide(&apps, self.total_mb, stalled.as_secs_f64(), since, full) {
            Step::Wait => {}
            Step::Squeeze => {
                if self.squeezed.is_none_or(|t| t.elapsed().as_secs() > 10) {
                    self.squeezed = Some(now);
                    for a in apps.iter().filter(|a| !a.focused && a.mb > 100) {
                        squeeze(&a.id, a.mb / 4);
                    }
                }
            }
            Step::Pause(id) => {
                if let Some(a) = find(&id) {
                    self.stop(&a, "memory ran out");
                    self.step = now;
                    self.show(&format!("{} was paused: memory ran out.", a.name), false);
                }
            }
            Step::End(id) => {
                if let Some(a) = find(&id)
                    && end(&id).is_ok()
                {
                    eprintln!("ended {} ({} MB): no memory left", a.name, a.mb);
                    self.step = now;
                    self.show(
                        &format!("{} was closed: no memory was left.", a.name),
                        false,
                    );
                }
            }
        }
    }

    /// Lets paused apps continue when there is room for them again.
    fn go_on(&mut self) {
        if self.state.asking || self.ours.is_empty() || self.calm.elapsed().as_secs() < 8 {
            return;
        }
        let apps = apps();
        self.ours.retain(|id, _| apps.iter().any(|a| a.id == *id));
        let info = fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let free = field(&info, "MemAvailable") / 1024;
        let next = apps
            .iter()
            .filter(|a| a.paused && self.ours.get(&a.id).is_some_and(|n| *n < 3))
            .min_by_key(|a| a.mb)
            .cloned();
        if let Some(a) = next {
            let away = number(&group(&a.id).join("memory.swap.current")) / MB;
            if away + self.total_mb / 10 < free && pause(&a.id, false).is_ok() {
                eprintln!("{} continues", a.name);
                self.calm = Instant::now();
                self.show("", false);
            }
        }
    }

    fn command(&mut self, words: &[&str], user: u32) -> Result<()> {
        let mine: Vec<App> = apps()
            .into_iter()
            .filter(|a| user == 0 || a.user == user)
            .collect();
        let one = |id: &str| {
            mine.iter()
                .find(|a| a.id == id)
                .cloned()
                .context("no such app")
        };
        match words {
            ["pause-all"] => {
                for a in &mine {
                    let _ = pause(&a.id, true);
                }
                self.show("Everything is paused.", true);
            }
            ["continue-all"] => {
                for a in &mine {
                    let _ = pause(&a.id, false);
                }
                self.ours.clear();
                self.show("", false);
            }
            ["end-greedy"] => {
                for id in greedy(&mine, self.total_mb) {
                    let _ = end(&id);
                }
                return self.command(&["continue-all"], user);
            }
            ["end-all"] => {
                for a in &mine {
                    let _ = end(&a.id);
                }
                self.ours.clear();
                self.show("Every app was closed.", false);
            }
            ["continue", id] => {
                pause(&one(id)?.id, false)?;
                self.ours.remove(*id);
                self.show("", false);
            }
            ["end", id] => {
                end(&one(id)?.id)?;
                std::thread::sleep(Duration::from_millis(100));
                self.show("", self.state.asking);
            }
            ["ok"] => self.show("", false),
            _ => bail!("unknown command"),
        }
        Ok(())
    }
}

fn caller(s: &UnixStream) -> Result<u32> {
    let mut who = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: u32::MAX,
    };
    let mut size = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the pointers lead to a ucred and to its size, both alive during the call.
    let r = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut who).cast(),
            &raw mut size,
        )
    };
    ensure!(r == 0, "asking who is calling");
    Ok(who.uid)
}

/// Sends a command to the guard.
pub fn send(words: &[String]) -> Result<()> {
    let mut s = UnixStream::connect(SOCKET).context("the guard is not running")?;
    s.write_all(words.join(" ").as_bytes())?;
    s.shutdown(std::net::Shutdown::Write)?;
    let mut answer = String::new();
    s.read_to_string(&mut answer)?;
    ensure!(answer == "ok", "{answer}");
    Ok(())
}

pub fn run() -> Result<()> {
    let info = fs::read_to_string("/proc/meminfo")?;
    let total_mb = field(&info, "MemTotal") / 1024;
    if let Err(e) = compressed_swap(total_mb) {
        eprintln!("no compressed swap: {e:#}");
    }
    // This program must keep running when nothing else does.
    // SAFETY: the parameter struct is plain numbers, for which zero is valid, and it is alive.
    unsafe {
        let mut p: libc::sched_param = std::mem::zeroed();
        p.sched_priority = 1;
        libc::sched_setscheduler(0, libc::SCHED_RR, &raw const p);
        libc::mlockall(libc::MCL_CURRENT | libc::MCL_FUTURE);
    }
    fs::create_dir_all(DIR)?;
    crate::store::remove(Path::new(SOCKET))?;
    let door = UnixListener::bind(SOCKET)?;
    door.set_nonblocking(true)?;
    fs::set_permissions(SOCKET, fs::Permissions::from_mode(0o666))?;
    let now = Instant::now();
    let mut g = Guard {
        total_mb,
        state: State {
            note: "-".into(),
            ..State::default()
        },
        ours: HashMap::new(),
        stalled: None,
        calm: now,
        step: now,
        squeezed: None,
    };
    g.show("", false);
    let mut keys = Keys {
        boards: HashMap::new(),
        looked: None,
        super_down: false,
        down_since: None,
    };
    let waited = || -> u64 {
        let t = fs::read_to_string("/proc/pressure/memory").unwrap_or_default();
        t.lines()
            .find(|l| l.starts_with("full"))
            .and_then(|l| l.rsplit_once("total=")?.1.parse().ok())
            .unwrap_or(0)
    };
    let mut last = (Instant::now(), waited());
    let mut reserved: Option<Instant> = None;
    loop {
        if reserved.is_none_or(|t| t.elapsed().as_secs() >= 10) {
            reserve(total_mb);
            reserved = Some(Instant::now());
        }
        keys.look();
        let mut fds = vec![libc::pollfd {
            fd: door.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        }];
        fds.extend(keys.boards.values().map(|f| libc::pollfd {
            fd: f.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        }));
        let busy = g.stalled.is_some() || keys.down_since.is_some();
        let wait = if busy { 200 } else { 500 };
        // SAFETY: the pointer and length describe the list above.
        unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, wait) };
        let press = keys.read();
        let words: &[&str] = match press {
            Press::None => &[],
            Press::Short if g.state.asking => &["end-greedy"],
            Press::Short => &["pause-all"],
            Press::Long => &["end-all"],
        };
        if !words.is_empty() {
            eprintln!("choke key: {}", words[0]);
            let _ = g.command(words, 0);
        }
        while let Ok((mut s, _)) = door.accept() {
            // Nobody may hold up the guard by saying nothing.
            let _ = s.set_nonblocking(false);
            let _ = s.set_read_timeout(Some(Duration::from_millis(200)));
            let mut text = String::new();
            let read = (&mut s).take(1024).read_to_string(&mut text);
            let words: Vec<&str> = text.split_whitespace().collect();
            let done = match read {
                Ok(_) => caller(&s).and_then(|u| g.command(&words, u)),
                Err(e) => Err(e.into()),
            };
            let answer = done.map_or_else(|e| format!("{e:#}"), |()| "ok".into());
            let _ = s.write_all(answer.as_bytes());
        }
        let took = last.0.elapsed();
        if took >= Duration::from_millis(200) {
            let total = waited();
            let share = total.saturating_sub(last.1) as f64 / took.as_micros() as f64;
            last = (Instant::now(), total);
            g.act(share);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, mb: u64, focused: bool, paused: bool) -> App {
        App {
            id: id.into(),
            name: id.into(),
            user: 1000,
            mb,
            paused,
            focused,
        }
    }

    #[test]
    fn background_goes_first() {
        let apps = [
            app("game", 6000, true, false),
            app("browser", 3000, false, false),
            app("notes", 40, false, false),
        ];
        assert_eq!(decide(&apps, 8000, 0.2, 9.0, false), Step::Wait);
        assert_eq!(decide(&apps, 8000, 0.7, 9.0, false), Step::Squeeze);
        let p = |id: &str| Step::Pause(id.into());
        assert_eq!(decide(&apps, 8000, 1.2, 9.0, false), p("browser"));
        // Give the last step time to help.
        assert_eq!(decide(&apps, 8000, 1.4, 0.2, false), Step::Wait);
    }

    #[test]
    fn app_in_use_is_the_last_resort() {
        let apps = [
            app("game", 6000, true, false),
            app("browser", 3000, false, true),
            app("notes", 40, false, false),
        ];
        assert_eq!(decide(&apps, 8000, 3.0, 9.0, false), Step::Wait);
        let p = Step::Pause("game".into());
        assert_eq!(decide(&apps, 8000, 4.5, 9.0, false), p);
        // With no room at all, the paused one is closed, not the one in use.
        let e = Step::End("browser".into());
        assert_eq!(decide(&apps, 8000, 4.5, 9.0, true), e);
    }

    #[test]
    fn second_press_ends_only_greedy_apps() {
        let apps = [app("a", 5000, true, true), app("b", 100, false, true)];
        assert_eq!(greedy(&apps, 8000), ["a"]);
        let small = [app("a", 50, true, true), app("b", 100, false, true)];
        assert_eq!(greedy(&small, 8000), ["b"]);
        assert!(greedy(&[], 8000).is_empty());
    }

    #[test]
    fn names_and_numbers() {
        assert_eq!(
            app_name("app-org.gnome.Builder-1a2f.scope"),
            "org.gnome.Builder"
        );
        assert_eq!(app_name("app-foot-12.scope"), "foot");
        assert_eq!(app_name("app-steam@77.service"), "steam");
        assert_eq!(field("MemTotal:  100 kB\nSwapFree:  7 kB\n", "SwapFree"), 7);
    }
}
