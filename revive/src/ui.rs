//! Plain terminal screens: menus, questions and a progress line.

use anyhow::{Result, bail};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::style::Stylize;
use crossterm::{cursor, execute, queue, terminal};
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
        if self.tty {
            eprintln!();
        }
    }
}

pub fn title(text: &str) {
    println!("\n{}\n", format!("== {text} ==").cyan().bold());
}

pub fn good(text: &str) {
    println!("{} {text}", "ok".green().bold());
}

pub fn warn(text: &str) {
    println!("{} {text}", "!!".yellow().bold());
}

pub fn bad(text: &str) {
    println!("{} {text}", "xx".red().bold());
}

pub fn ask(question: &str, default: &str) -> Result<String> {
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
    let a = ask(&format!("{question} (y/N)"), "")?;
    Ok(matches!(a.to_lowercase().as_str(), "y" | "yes"))
}

/// Counts down and returns true, or false if Esc was pressed. Only Esc, because the
/// terminal itself can send other events right after a start.
pub fn countdown(text: &str, seconds: u64) -> Result<bool> {
    use crossterm::event::{Event, KeyCode, poll, read};
    use std::time::{Duration, Instant};
    println!("{text}");
    let tty = io::stdin().is_terminal();
    if tty {
        crossterm::terminal::enable_raw_mode()?;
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
        crossterm::terminal::disable_raw_mode()?;
    }
    println!("\r{}\x1b[K", if go { "" } else { "  Stopped." });
    Ok(go)
}

pub fn pause() -> Result<()> {
    if io::stdin().is_terminal() {
        ask("\nPress Enter to go back", "")?;
    }
    Ok(())
}

struct Raw;

impl Raw {
    fn new() -> Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), cursor::Hide)?;
        Ok(Self)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let _ = execute!(io::stdout(), cursor::Show);
    }
}

pub fn password(question: &str) -> Result<String> {
    if !io::stdin().is_terminal() {
        return ask(question, "");
    }
    print!("{question}: ");
    io::stdout().flush()?;
    let mut text = String::new();
    {
        let _raw = Raw::new()?;
        loop {
            let Event::Key(k) = event::read()? else {
                continue;
            };
            if k.kind == KeyEventKind::Release {
                continue;
            }
            match k.code {
                KeyCode::Enter => break,
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                    bail!("cancelled")
                }
                KeyCode::Char(c) => text.push(c),
                _ => {}
            }
        }
    }
    println!();
    Ok(text)
}

/// Lets the user pick a line. `None` means they pressed Escape or q.
/// Without a real terminal it falls back to numbered answers.
pub fn menu(heading: &str, items: &[(String, String)]) -> Result<Option<usize>> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        println!("{heading}");
        for (i, (name, about)) in items.iter().enumerate() {
            println!("  {}. {name}  {about}", i + 1);
        }
        let n = ask("Number", "")?;
        return Ok(n
            .parse()
            .ok()
            .filter(|n| (1..=items.len()).contains(n))
            .map(|n: usize| n - 1));
    }
    let wide = items.iter().map(|i| i.0.chars().count()).max().unwrap_or(0);
    let (cols, rows) = terminal::size().unwrap_or((80, 24));
    let page = items.len().min(usize::from(rows.saturating_sub(6)).max(3));
    let mut out = io::stdout();
    println!("{}\n", heading.bold());
    let _raw = Raw::new()?;
    let (mut at, mut top) = (0usize, 0usize);
    let mut first = true;
    loop {
        top = top.min(at).max((at + 1).saturating_sub(page));
        if !first {
            queue!(out, cursor::MoveUp(page as u16 + 1))?;
        }
        first = false;
        for (i, (name, about)) in items.iter().enumerate().skip(top).take(page) {
            let pad = " ".repeat(wide - name.chars().count());
            let line: String =
                format!(" {} {name}{pad}   {about}", if i == at { ">" } else { " " })
                    .chars()
                    .take(usize::from(cols).saturating_sub(1))
                    .collect();
            queue!(out, terminal::Clear(terminal::ClearType::CurrentLine))?;
            if i == at {
                write!(out, "{}\r\n", line.black().on_cyan())?;
            } else {
                write!(out, "{line}\r\n")?;
            }
        }
        queue!(out, terminal::Clear(terminal::ClearType::CurrentLine))?;
        write!(
            out,
            "{}\r\n",
            "Arrows to move, Enter to choose, Esc to go back".dark_grey()
        )?;
        out.flush()?;
        let Event::Key(k) = event::read()? else {
            continue;
        };
        if k.kind == KeyEventKind::Release {
            continue;
        }
        match k.code {
            KeyCode::Up | KeyCode::Char('k') => at = at.checked_sub(1).unwrap_or(items.len() - 1),
            KeyCode::Down | KeyCode::Char('j') => at = (at + 1) % items.len(),
            KeyCode::PageUp => at = at.saturating_sub(page),
            KeyCode::PageDown => at = (at + page).min(items.len() - 1),
            KeyCode::Home => at = 0,
            KeyCode::End => at = items.len() - 1,
            KeyCode::Enter => return Ok(Some(at)),
            KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyCode::Char(c) if c.is_ascii_digit() => {
                let n = c as usize - '0' as usize;
                if (1..=items.len()).contains(&n) {
                    at = n - 1;
                }
            }
            _ => {}
        }
    }
}
