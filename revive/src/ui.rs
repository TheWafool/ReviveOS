//! Menus, questions and progress. Inside Revive's window when it is open (see `window`),
//! otherwise as plain lines in the terminal.

use crate::window::{self, Button};
use anyhow::{Result, bail};
use crossterm::style::Stylize;
use crossterm::terminal;
use std::io::{self, BufRead, IsTerminal, Write};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

pub fn size(bytes: u64) -> String {
    let b = bytes as f64;
    match bytes {
        0..1_000_000 => format!("{:.0} KB", b / 1e3),
        1_000_000..1_000_000_000 => format!("{:.0} MB", b / 1e6),
        _ => format!("{:.1} GB", b / 1e9),
    }
}

pub struct Progress {
    label: String,
    total: u64,
    done: AtomicU64,
    shown: Mutex<Instant>,
    started: Instant,
    tty: bool,
}

impl Progress {
    pub fn new(label: &str, total: u64) -> Self {
        let p = Self {
            label: label.to_owned(),
            total,
            done: AtomicU64::new(0),
            shown: Mutex::new(Instant::now()),
            started: Instant::now(),
            tty: io::stderr().is_terminal(),
        };
        p.draw(0);
        p
    }

    pub fn add(&self, n: u64) {
        let done = self.done.fetch_add(n, Ordering::Relaxed) + n;
        let Ok(mut shown) = self.shown.try_lock() else {
            return;
        };
        let pause = if self.tty { 150 } else { 5000 };
        if shown.elapsed() > Duration::from_millis(pause) {
            *shown = Instant::now();
            self.draw(done);
        }
    }

    /// Takes back progress when a download has to start over.
    pub fn sub(&self, n: u64) {
        self.done.fetch_sub(n, Ordering::Relaxed);
    }

    fn draw(&self, done: u64) {
        let share = (done as f64 / self.total.max(1) as f64).min(1.0);
        let speed = done as f64 / self.started.elapsed().as_secs_f64().max(0.5);
        let text = format!(
            "{}  {:>3.0}%  {} of {}  {}/s",
            self.label,
            share * 100.0,
            size(done),
            size(self.total),
            size(speed as u64)
        );
        if window::bar(Some((&text, share))) {
            return;
        }
        if self.tty {
            let filled = (share * 20.0) as usize;
            let bar = format!("{}{}", "#".repeat(filled), "-".repeat(20 - filled));
            eprint!("\r\x1b[K[{bar}] {text}");
        } else {
            eprintln!("{text}");
        }
    }

    pub fn finish(&self) {
        self.draw(self.total);
        if window::bar(None) {
            return;
        }
        if self.tty {
            eprintln!();
        }
    }
}

/// Prints a line, like `println!`, but inside the window when it is open.
#[macro_export]
macro_rules! say {
    () => { $crate::ui::say("") };
    ($($t:tt)*) => { $crate::ui::say(&format!($($t)*)) };
}

pub fn say(text: &str) {
    if !window::say(text, None) {
        println!("{text}");
    }
}

pub fn title(text: &str) {
    if !window::page(text, "") {
        println!("\n{}\n", format!("== {text} ==").cyan().bold());
    }
}

pub fn good(text: &str) {
    if !window::say(text, Some(window::Mark::Good)) {
        println!("{} {text}", "ok".green().bold());
    }
}

pub fn warn(text: &str) {
    if !window::say(text, Some(window::Mark::Warn)) {
        println!("{} {text}", "!!".yellow().bold());
    }
}

pub fn bad(text: &str) {
    if !window::say(text, Some(window::Mark::Bad)) {
        println!("{} {text}", "xx".red().bold());
    }
}

/// Asks for one line. In the window, Esc cancels with an error.
pub fn ask(question: &str, default: &str) -> Result<String> {
    if window::is_open() {
        return window::ask(question.trim(), default, false);
    }
    if default.is_empty() {
        print!("{question}: ");
    } else {
        print!("{question} [{default}]: ");
    }
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().lock().read_line(&mut line)? == 0 {
        bail!("no answer: input was closed");
    }
    let line = line.trim();
    Ok(if line.is_empty() { default } else { line }.to_owned())
}

/// Yes or no. Enter alone always means no, so nothing risky happens by accident.
pub fn confirm(question: &str) -> Result<bool> {
    if window::is_open() {
        let b = [Button::new("No"), Button::new("Yes")];
        return Ok(window::buttons(question.trim(), &b, None)? == Some(1));
    }
    let a = ask(&format!("{question} (y/N)"), "")?;
    Ok(matches!(a.to_lowercase().as_str(), "y" | "yes"))
}

/// Counts down and returns true, or false if Esc was pressed. Only Esc, because the
/// terminal itself can send other events right after a start.
pub fn countdown(text: &str, seconds: u64) -> Result<bool> {
    use crossterm::event::{Event, KeyCode, poll, read};
    if window::is_open() {
        let b = [Button::new("Continue now"), Button::new("Stop")];
        return Ok(window::buttons(text.trim(), &b, Some((seconds, 0)))? == Some(0));
    }
    println!("{text}");
    let tty = io::stdin().is_terminal();
    if tty {
        terminal::enable_raw_mode()?;
    }
    let begin = Instant::now();
    let mut go = true;
    while go && begin.elapsed().as_secs() < seconds {
        print!(
            "\r  Continuing in {} s. Press Esc to stop. \x1b[K",
            seconds - begin.elapsed().as_secs()
        );
        io::stdout().flush()?;
        // Without a working keyboard the countdown still goes on.
        if tty && poll(Duration::from_millis(250)).unwrap_or(false) {
            go = !matches!(read(), Ok(Event::Key(k)) if k.code == KeyCode::Esc);
        } else if !tty {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    if tty {
        terminal::disable_raw_mode()?;
    }
    println!("\r{}\x1b[K", if go { "" } else { "  Stopped." });
    Ok(go)
}

pub fn password(question: &str) -> Result<String> {
    if window::is_open() {
        return window::ask(question, "", true);
    }
    if !io::stdin().is_terminal() {
        return ask(question, "");
    }
    print!("{question}: ");
    io::stdout().flush()?;
    let hidden = Hidden::new()?;
    let mut line = String::new();
    let n = io::stdin().lock().read_line(&mut line);
    drop(hidden);
    println!();
    if n? == 0 {
        bail!("no answer: input was closed");
    }
    Ok(line.trim_end_matches(['\n', '\r']).to_owned())
}

/// Typed characters do not appear until this goes away.
struct Hidden(libc::termios);

impl Hidden {
    fn new() -> Result<Self> {
        // SAFETY: termios is plain data and the calls only read and write it.
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            if libc::tcgetattr(0, &mut t) != 0 {
                bail!("this terminal cannot hide a password");
            }
            let old = Self(t);
            t.c_lflag &= !libc::ECHO;
            libc::tcsetattr(0, libc::TCSAFLUSH, &t);
            Ok(old)
        }
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        // SAFETY: puts back the settings read above.
        unsafe { libc::tcsetattr(0, libc::TCSAFLUSH, &self.0) };
    }
}

/// Lets the user pick a line. `None` means they went back.
/// Outside the window it asks for a number.
pub fn menu(heading: &str, items: &[(String, String)]) -> Result<Option<usize>> {
    if window::is_open() {
        return window::list(heading, items, 0);
    }
    println!("{heading}");
    for (i, (name, about)) in items.iter().enumerate() {
        println!("  {}. {name}  {about}", i + 1);
    }
    let n = ask("Number", "")?;
    Ok(n.parse()
        .ok()
        .filter(|n| (1..=items.len()).contains(n))
        .map(|n: usize| n - 1))
}
