//! Revive's window: one centered box that every page is shown in, with the logo in its
//! corner. Works on the PC's own text screen and in any terminal of at least 80x24.

use crate::logo;
use crate::screen::{self, Color, Grid, Kind};
use anyhow::{Result, bail};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal;
use std::io::{self, IsTerminal};
use std::os::fd::AsRawFd;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub enum Mark {
    /// Worth reading, such as a choice.
    Note,
    Good,
    Warn,
    Bad,
}

impl Mark {
    fn sign(self) -> (&'static str, Color) {
        match self {
            Self::Note => ("•", Color::Main),
            Self::Good => ("√", Color::Green),
            Self::Warn => ("!", Color::Yellow),
            Self::Bad => ("x", Color::Red),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

struct Window {
    grid: Grid,
    title: String,
    about: String,
    /// The current step and how many there are.
    steps: Option<(usize, usize)>,
    stages: Option<(Vec<String>, usize)>,
    log: Vec<(Option<Mark>, String)>,
    bar: Option<(String, f64)>,
    logo: Option<(usize, usize, Vec<Color>)>,
}

static WINDOW: Mutex<Option<Window>> = Mutex::new(None);

/// The user pressed Esc instead of answering.
#[derive(Debug)]
pub struct Cancelled;

impl std::fmt::Display for Cancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("cancelled")
    }
}

impl std::error::Error for Cancelled {}

fn lock() -> MutexGuard<'static, Option<Window>> {
    WINDOW.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with<T>(job: impl FnOnce(&mut Window) -> T) -> Option<T> {
    lock().as_mut().map(job)
}

pub fn is_open() -> bool {
    lock().is_some()
}

/// Closes the window when it goes away.
pub struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        close();
    }
}

/// Opens the window. `None` if this terminal cannot show it; everything then prints plain
/// lines instead.
pub fn open() -> Option<Open> {
    let fd = io::stdout().as_raw_fd();
    let plain = std::env::var_os("REVIVE_PLAIN").is_some()
        || std::env::var("TERM").is_ok_and(|t| t == "dumb");
    if plain || !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return None;
    }
    let kind = Kind::of(fd);
    if kind == Kind::Console {
        screen::readable_font(fd);
    }
    let (cols, rows) = screen::size(fd)?;
    if cols < 80 || rows < 24 {
        return None;
    }
    terminal::enable_raw_mode().ok()?;
    let mut start = Vec::new();
    match kind {
        Kind::Console => start.extend(screen::colors()),
        Kind::Window | Kind::Simple => start.extend(b"\x1b[?1049h"),
    }
    start.extend(b"\x1b[?25l");
    let _ = screen::send(&start);
    *lock() = Some(Window {
        grid: Grid::new(cols, rows, kind),
        title: String::new(),
        about: String::new(),
        steps: None,
        stages: None,
        log: Vec::new(),
        bar: None,
        logo: None,
    });
    Some(Open)
}

fn close() {
    let Some(w) = lock().take() else { return };
    let _ = match w.grid.kind {
        Kind::Console => screen::send(&screen::normal()),
        Kind::Window | Kind::Simple => screen::send(b"\x1b[0m\x1b[?25h\x1b[?1049l"),
    };
    let _ = terminal::disable_raw_mode();
}

/// Gives the whole terminal to a job, such as a command line, and then comes back.
pub fn outside<T>(job: impl FnOnce() -> T) -> T {
    let old = lock().take().inspect(|w| {
        let _ = match w.grid.kind {
            Kind::Console => screen::send(&screen::normal()),
            Kind::Window | Kind::Simple => screen::send(b"\x1b[0m\x1b[?25h\x1b[?1049l"),
        };
        let _ = terminal::disable_raw_mode();
    });
    let result = job();
    if let Some(mut w) = old {
        let open = open();
        // The window stays open until its first owner closes it.
        std::mem::forget(open);
        let _ = with(|new| {
            std::mem::swap(new, &mut w);
            std::mem::swap(&mut new.grid, &mut w.grid);
            new.grid.forget();
        });
    }
    result
}

/// Starts a new page.
pub fn page(title: &str, about: &str) -> bool {
    with(|w| {
        w.title = title.trim().to_owned();
        w.about = about.trim().to_owned();
        (w.steps, w.stages, w.bar) = (None, None, None);
        w.log.clear();
        w.show();
    })
    .is_some()
}

/// Shows how far a series of questions is.
pub fn step(at: usize, of: usize) {
    with(|w| w.steps = Some((at, of)));
}

/// A checklist for a longer job. `stage` moves it on.
pub fn stages(names: &[&str]) {
    with(|w| {
        w.stages = Some((names.iter().map(|n| (*n).to_owned()).collect(), 0));
        w.show();
    });
}

pub fn stage(at: usize) {
    with(|w| {
        if let Some((_, now)) = &mut w.stages {
            *now = at;
        }
        w.show();
    });
}

/// Whether the current page says anything.
pub fn has_news() -> bool {
    with(|w| !w.log.is_empty()).unwrap_or(false)
}

/// Escape codes would break the layout.
fn clean(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => {
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            '\t' => out += "    ",
            '\n' => out.push('\n'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

pub fn say(text: &str, mark: Option<Mark>) -> bool {
    with(|w| {
        for (i, line) in clean(text).trim_matches('\n').split('\n').enumerate() {
            // No empty first line, and never two in a row.
            let blank = line.trim().is_empty();
            if !(blank && w.log.last().is_none_or(|l| l.1.is_empty())) {
                w.log
                    .push((mark.filter(|_| i == 0), line.trim_end().to_owned()));
            }
        }
        let extra = w.log.len().saturating_sub(500);
        w.log.drain(..extra);
        w.show();
    })
    .is_some()
}

pub fn bar(state: Option<(&str, f64)>) -> bool {
    with(|w| {
        w.bar = state.map(|(t, s)| (t.to_owned(), s));
        w.show();
    })
    .is_some()
}

/// Breaks text into lines, at spaces where possible.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(10);
    // Short lines keep their columns.
    if text.chars().count() <= width {
        return vec![text.to_owned()];
    }
    let indent: String = text.chars().take_while(|c| *c == ' ').take(12).collect();
    let mut out = Vec::new();
    let mut line = indent.clone();
    let mut empty = true;
    for word in text.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        let long = line.chars().count() + usize::from(!empty) + word.len() > width;
        if long && !empty {
            out.push(std::mem::replace(&mut line, indent.clone()));
            empty = true;
        }
        if !empty {
            line.push(' ');
        }
        while line.chars().count() + word.len() > width {
            let rest = word.split_off(width - line.chars().count());
            line.extend(&word);
            out.push(std::mem::replace(&mut line, indent.clone()));
            word = rest;
        }
        line.extend(&word);
        empty = false;
    }
    out.push(line);
    out
}

fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let mut s: String = text.chars().take(width.saturating_sub(1)).collect();
    s.push('…');
    s
}

const PAD: usize = 5;

impl Window {
    /// Draws everything around the content and returns the room that is left for it.
    fn base(&mut self, keys: &[(&str, &str)]) -> Area {
        if let Some((cols, rows)) = screen::size(io::stdout().as_raw_fd())
            && (cols, rows) != (self.grid.cols, self.grid.rows)
            && cols >= 40
            && rows >= 12
        {
            self.grid = Grid::new(cols, rows, self.grid.kind);
        }
        let g = &mut self.grid;
        g.clear();
        let w = g.cols.saturating_sub(4).min(126).max(g.cols.min(80));
        let h = g.rows.saturating_sub(2).min(44).max(g.rows.min(24));
        let (x, y) = ((g.cols - w) / 2, (g.rows - h) / 2);
        g.fill(x, y, w, h, Color::Panel);
        g.frame(x, y, w, h, Color::Line);
        let high = match h {
            38.. => 20,
            30.. => 16,
            _ => 12,
        };
        if self.logo.as_ref().is_none_or(|l| l.0 != high) {
            let (wide, dots) = logo::draw(high, logo::WHOLE, Color::Panel);
            self.logo = Some((high, wide, dots));
        }
        let mut left = w - 2 * PAD;
        if let Some((_, wide, dots)) = &self.logo {
            logo::put(g, x + w - wide - 3, y + 1, &(*wide, dots.clone()));
            left = left.saturating_sub(wide + 1);
        }
        let top = high / 2;
        let row = y + top.saturating_sub(5).max(1);
        g.text(x + PAD, row, "R E V I V E", Color::Main);
        g.text(x + PAD, row + 2, &cut(&self.title, left), Color::Light);
        for (i, l) in wrap(&self.about, left).iter().take(2).enumerate() {
            g.text(x + PAD, row + 3 + i, l, Color::Grey);
        }
        let mut from = y + top + 2;
        if let Some((at, of)) = self.steps {
            let one = (w - 2 * PAD + 1) / of.max(1);
            for i in 0..of {
                let color = if i < at { Color::Main } else { Color::Dim };
                g.text(x + PAD + i * one, from, &"─".repeat(one - 1), color);
            }
            from += 1;
        }
        let mut at = x + PAD;
        for (key, what) in keys {
            at = g.text(at, y + h - 2, key, Color::Main) + 1;
            at = g.text(at, y + h - 2, what, Color::Grey) + 4;
        }
        let area = Area {
            x: x + PAD,
            y: from + 1,
            w: w - 2 * PAD,
            h: (y + h).saturating_sub(from + 4),
        };
        self.checklist(area)
    }

    fn checklist(&mut self, mut a: Area) -> Area {
        let Some((names, now)) = &self.stages else {
            return a;
        };
        let gap = if a.h >= names.len() * 2 + 7 { 2 } else { 1 };
        for (i, n) in names.iter().enumerate() {
            let (sign, color, text) = match i.cmp(now) {
                std::cmp::Ordering::Less => ("√", Color::Green, Color::Grey),
                std::cmp::Ordering::Equal => ("►", Color::Main, Color::Text),
                std::cmp::Ordering::Greater => ("•", Color::Dim, Color::Dim),
            };
            self.grid.text(a.x + 1, a.y + i * gap, sign, color);
            self.grid.text(a.x + 4, a.y + i * gap, n, text);
        }
        let used = names.len() * gap + 1;
        (a.y, a.h) = (a.y + used, a.h.saturating_sub(used));
        a
    }

    /// The last lines that were said, at most `most` rows. Returns how many it used.
    fn news(&mut self, a: Area, most: usize) -> usize {
        let mut rows = Vec::new();
        for (mark, text) in &self.log {
            for (i, l) in wrap(text, a.w - 3).into_iter().enumerate() {
                rows.push((mark.filter(|_| i == 0), mark.is_some(), l));
            }
        }
        let skip = rows.len().saturating_sub(most);
        let last = rows.len().saturating_sub(1);
        for (i, (mark, marked, text)) in rows.iter().enumerate().skip(skip) {
            if let Some((sign, color)) = mark.map(Mark::sign) {
                self.grid.text(a.x, a.y + i - skip, sign, color);
            }
            let color = if *marked || i == last {
                Color::Text
            } else {
                Color::Grey
            };
            let x = if *marked { a.x + 2 } else { a.x };
            self.grid.text(x, a.y + i - skip, text, color);
        }
        rows.len() - skip
    }

    fn send(&mut self) {
        let _ = screen::send(&self.grid.changes());
    }

    /// The page while something is running.
    fn show(&mut self) {
        let a = self.base(&[]);
        let room = if self.bar.is_some() { 4 } else { 0 };
        self.news(a, a.h.saturating_sub(room));
        if let Some((text, share)) = &self.bar {
            let y = a.y + a.h - 2;
            self.grid.text(a.x, y - 1, &cut(text, a.w), Color::Grey);
            let full = (share * a.w as f64) as usize;
            self.grid.fill(a.x, y + 1, a.w, 1, Color::Shade);
            self.grid.fill(a.x, y + 1, full, 1, Color::Main);
        }
        self.send();
    }
}

/// The next key press, or `None` when the time is up.
fn key(wait: Option<Duration>) -> Result<Option<KeyEvent>> {
    let end = wait.map(|w| Instant::now() + w);
    loop {
        if let Some(end) = end
            && !event::poll(end.saturating_duration_since(Instant::now()))?
        {
            return Ok(None);
        }
        match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => {
                if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                    return Ok(Some(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)));
                }
                return Ok(Some(k));
            }
            Event::Resize(..) => {
                return Ok(Some(KeyEvent::new(KeyCode::Null, KeyModifiers::NONE)));
            }
            _ => {}
        }
    }
}

/// Which rows of a list are visible.
fn scroll(top: usize, at: usize, page: usize) -> usize {
    top.min(at).max((at + 1).saturating_sub(page))
}

/// Lets the user pick a line. Long lists can be searched by typing.
pub fn list(about: &str, items: &[(String, String)], start: usize) -> Result<Option<usize>> {
    let search = items.len() > 15;
    let mut at = start.min(items.len().saturating_sub(1));
    // Begins with what is selected near the middle.
    let mut top = at.saturating_sub(6);
    let mut typed = String::new();
    loop {
        let low = typed.to_lowercase();
        let found: Vec<usize> = (0..items.len())
            .filter(|i| {
                low.is_empty()
                    || items[*i].0.to_lowercase().contains(&low)
                    || items[*i].1.to_lowercase().contains(&low)
            })
            .collect();
        at = at.min(found.len().saturating_sub(1));
        let mut page = 1;
        with(|w| {
            if !about.is_empty() {
                about.clone_into(&mut w.about);
            }
            let keys: &[_] = if search {
                &[
                    ("Type", "search"),
                    ("↑↓", "move"),
                    ("Enter", "choose"),
                    ("Esc", "back"),
                ]
            } else {
                &[("↑↓", "move"), ("Enter", "choose"), ("Esc", "back")]
            };
            let mut a = w.base(keys);
            let used = w.news(a, a.h / 3);
            if used > 0 {
                (a.y, a.h) = (a.y + used + 1, a.h.saturating_sub(used + 1));
            }
            if search {
                w.grid.text(a.x, a.y, "Search", Color::Grey);
                w.grid.fill(a.x + 8, a.y, a.w - 8, 1, Color::Shade);
                let end = w.grid.text(a.x + 9, a.y, &typed, Color::Text);
                w.grid.text(end, a.y, "█", Color::Main);
                (a.y, a.h) = (a.y + 2, a.h.saturating_sub(2));
                if found.is_empty() {
                    w.grid.text(a.x + 3, a.y, "Nothing found", Color::Grey);
                }
            }
            let n = found.len().max(1);
            // As airy as the room allows.
            let step = (1..=3).rev().find(|s| n * s <= a.h).unwrap_or(1);
            page = (a.h / step).max(1);
            top = scroll(top, at, page).min(found.len().saturating_sub(page));
            let wide = items
                .iter()
                .map(|i| i.0.chars().count())
                .max()
                .unwrap_or(0)
                .min(a.w * 3 / 5);
            for (row, i) in found.iter().enumerate().skip(top).take(page) {
                let (name, note) = &items[*i];
                let y = a.y + (row - top) * step + usize::from(step == 3);
                let here = row == at;
                if here {
                    let (from, tall) = if step == 3 { (y - 1, 3) } else { (y, 1) };
                    w.grid.fill(a.x, from, a.w, tall, Color::Shade);
                    w.grid.fill(a.x, from, 1, tall, Color::Main);
                }
                let (c1, c2) = if here {
                    (Color::Light, Color::Text)
                } else {
                    (Color::Text, Color::Grey)
                };
                w.grid.text(a.x + 3, y, &cut(name, wide), c1);
                let x = a.x + 3 + wide + 4;
                w.grid
                    .text(x, y, &cut(note, (a.x + a.w).saturating_sub(x + 1)), c2);
            }
            if found.len() > page {
                let more = format!("{} of {}", at + 1, found.len());
                w.grid
                    .text(a.x + a.w - more.len(), a.y + a.h, &more, Color::Grey);
            }
            w.send();
        });
        let Some(k) = key(None)? else { continue };
        let last = found.len().saturating_sub(1);
        match k.code {
            KeyCode::Up => at = at.checked_sub(1).unwrap_or(last),
            KeyCode::Down | KeyCode::Tab => at = if at >= last { 0 } else { at + 1 },
            KeyCode::PageUp => at = at.saturating_sub(page),
            KeyCode::PageDown => at = (at + page).min(last),
            KeyCode::Home => at = 0,
            KeyCode::End => at = last,
            KeyCode::Enter => {
                if let Some(i) = found.get(at) {
                    return Ok(Some(*i));
                }
            }
            KeyCode::Esc if typed.is_empty() => return Ok(None),
            KeyCode::Esc => typed.clear(),
            KeyCode::Backspace => {
                typed.pop();
            }
            KeyCode::Char(c) if search => {
                typed.push(c);
                at = 0;
            }
            _ => {}
        }
    }
}

pub struct Button {
    pub text: String,
    /// Drawn as a warning.
    pub risky: bool,
}

impl Button {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            risky: false,
        }
    }

    pub fn risky(text: &str) -> Self {
        Self {
            risky: true,
            ..Self::new(text)
        }
    }
}

/// Buttons below what the page says. The first one is selected. With a timer, the given
/// button is pressed by itself after some seconds, unless the user presses a key.
pub fn buttons(
    question: &str,
    buttons: &[Button],
    timer: Option<(u64, usize)>,
) -> Result<Option<usize>> {
    let begin = Instant::now();
    let mut timer = timer;
    let mut at = 0;
    loop {
        let left = timer.map(|(s, _)| s.saturating_sub(begin.elapsed().as_secs()));
        if let Some((_, i)) = timer
            && left == Some(0)
        {
            return Ok(Some(i));
        }
        with(|w| {
            let a = w.base(&[("←→", "move"), ("Enter", "press"), ("Esc", "back")]);
            let text = wrap(question, a.w);
            let used = w.news(a, a.h.saturating_sub(text.len() + 6));
            let mut y = a.y + used + usize::from(used > 0);
            for l in text {
                w.grid.text(a.x, y, &l, Color::Light);
                y += 1;
            }
            let mut x = a.x;
            for (i, b) in buttons.iter().enumerate() {
                let mut label = b.text.clone();
                if let Some((_, auto)) = timer
                    && auto == i
                    && let Some(s) = left
                {
                    label += &format!(" ({s})");
                }
                let wide = label.chars().count() + 6;
                let (back, fore) = match (i == at, b.risky) {
                    (true, _) => (Color::Main, Color::Back),
                    (false, true) => (Color::Shade, Color::Yellow),
                    (false, false) => (Color::Shade, Color::Text),
                };
                w.grid.fill(x, y + 1, wide, 3, back);
                w.grid.text(x + 3, y + 2, &label, fore);
                x += wide + 2;
            }
            w.send();
        });
        let wait = timer.map(|_| Duration::from_millis(250));
        let Some(k) = key(wait)? else { continue };
        match k.code {
            KeyCode::Left | KeyCode::Up | KeyCode::BackTab => {
                at = at.checked_sub(1).unwrap_or(buttons.len() - 1);
            }
            KeyCode::Right | KeyCode::Down | KeyCode::Tab => at = (at + 1) % buttons.len(),
            KeyCode::Enter => return Ok(Some(at)),
            KeyCode::Esc => return Ok(None),
            // Not a real key press: the countdown goes on.
            _ => continue,
        }
        timer = None;
    }
}

pub struct Field {
    pub label: String,
    pub value: String,
    pub hint: String,
    pub secret: bool,
}

impl Field {
    pub fn new(label: &str, value: &str, hint: &str) -> Self {
        Self {
            label: label.to_owned(),
            value: value.to_owned(),
            hint: hint.to_owned(),
            secret: false,
        }
    }

    pub fn secret(label: &str, value: &str, hint: &str) -> Self {
        Self {
            secret: true,
            ..Self::new(label, value, hint)
        }
    }
}

/// Text fields. `check` gets the values and names the first wrong field and why.
/// Returns false if the user went back.
pub fn form(
    fields: &mut [Field],
    check: impl Fn(&[Field]) -> Option<(usize, String)>,
) -> Result<bool> {
    let mut at = 0;
    let mut problem: Option<(usize, String)> = None;
    loop {
        with(|w| {
            let mut a = w.base(&[("↑↓", "move"), ("Enter", "next"), ("Esc", "back")]);
            let used = w.news(a, a.h.saturating_sub(fields.len() * 3));
            if used > 0 {
                (a.y, a.h) = (a.y + used + 1, a.h.saturating_sub(used + 1));
            }
            let step = if a.h > fields.len() * 3 { 3 } else { 2 };
            let wide = fields.iter().map(|f| f.label.chars().count()).max();
            let x = a.x + wide.unwrap_or(0) + 3;
            let room = (a.w - (x - a.x)).min(46);
            for (i, f) in fields.iter().enumerate() {
                let y = a.y + i * step;
                let here = i == at;
                let color = if here { Color::Light } else { Color::Text };
                w.grid.text(a.x, y, &f.label, color);
                let line = if here { Color::Main } else { Color::Dim };
                let shown = if f.secret {
                    "•".repeat(f.value.chars().count())
                } else {
                    f.value.clone()
                };
                let skip = shown.chars().count().saturating_sub(room - 3);
                let shown: String = shown.chars().skip(skip).collect();
                w.grid.fill(x, y, room, 1, Color::Shade);
                w.grid.text(x, y, "▌", line);
                let end = w.grid.text(x + 1, y, &shown, Color::Text);
                if here {
                    w.grid.text(end, y, "█", Color::Main);
                }
                let (note, color) = match &problem {
                    Some((p, why)) if *p == i => (why, Color::Yellow),
                    _ => (&f.hint, Color::Grey),
                };
                let (nx, ny) = if a.x + a.w > x + room + 2 + note.chars().count() {
                    (x + room + 2, y)
                } else {
                    (x + 1, y + 1)
                };
                w.grid
                    .text(nx, ny, &cut(note, (a.x + a.w).saturating_sub(nx)), color);
            }
            w.send();
        });
        let Some(k) = key(None)? else { continue };
        match k.code {
            KeyCode::Up | KeyCode::BackTab => {
                at = at.checked_sub(1).unwrap_or(fields.len() - 1);
            }
            KeyCode::Down | KeyCode::Tab => at = (at + 1) % fields.len(),
            KeyCode::Enter => {
                // Only this field and the ones before it can be wrong already.
                problem = check(fields).filter(|p| p.0 <= at);
                match &problem {
                    Some((i, _)) => at = *i,
                    None if at + 1 == fields.len() => return Ok(true),
                    None => at += 1,
                }
            }
            KeyCode::Esc => return Ok(false),
            KeyCode::Backspace => {
                fields[at].value.pop();
                problem = None;
            }
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                fields[at].value.clear();
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                fields[at].value.push(c);
                problem = None;
            }
            _ => {}
        }
    }
}

/// One question on the current page.
pub fn ask(question: &str, default: &str, secret: bool) -> Result<String> {
    let mut f = [Field {
        secret,
        ..Field::new(question, default, "")
    }];
    if !form(&mut f, |_| None)? {
        bail!(Cancelled);
    }
    let value = std::mem::take(&mut f[0].value);
    Ok(if secret {
        value
    } else {
        value.trim().to_owned()
    })
}

/// A group in the package chooser.
pub struct Group {
    pub name: String,
    pub about: String,
    pub open: bool,
    pub items: Vec<Pick>,
}

pub struct Pick {
    pub name: String,
    pub about: String,
    pub on: bool,
}

impl Group {
    /// All on, all off, or some.
    fn state(&self) -> (&'static str, Color) {
        match self.items.iter().filter(|i| i.on).count() {
            0 => ("[ ]", Color::Grey),
            n if n == self.items.len() => ("[√]", Color::Green),
            _ => ("[-]", Color::Yellow),
        }
    }

    fn flip(&mut self) {
        let on = !self.items.iter().all(|i| i.on);
        self.items.iter_mut().for_each(|i| i.on = on);
    }
}

/// Groups that can be ticked as a whole, or opened and ticked one by one.
/// Returns false if the user went back.
pub fn chooser(groups: &mut [Group]) -> Result<bool> {
    let (mut at, mut top) = (0usize, 0usize);
    loop {
        let rows: Vec<(usize, Option<usize>)> = groups
            .iter()
            .enumerate()
            .flat_map(|(g, group)| {
                let items = if group.open { group.items.len() } else { 0 };
                std::iter::once((g, None)).chain((0..items).map(move |i| (g, Some(i))))
            })
            .collect();
        at = at.min(rows.len().saturating_sub(1));
        with(|w| {
            let mut a = w.base(&[
                ("↑↓", "move"),
                ("Space", "tick"),
                ("←→", "close, open"),
                ("Enter", "next"),
                ("Esc", "back"),
            ]);
            let used = w.news(a, a.h / 3);
            if used > 0 {
                (a.y, a.h) = (a.y + used + 1, a.h.saturating_sub(used + 1));
            }
            let step = if rows.len() * 2 <= a.h { 2 } else { 1 };
            let page = (a.h / step).max(1);
            top = scroll(top, at, page);
            for (row, (g, i)) in rows.iter().enumerate().skip(top).take(page) {
                let y = a.y + (row - top) * step;
                let here = row == at;
                if here {
                    w.grid.fill(a.x, y, a.w, 1, Color::Shade);
                    w.grid.fill(a.x, y, 1, 1, Color::Main);
                }
                let group = &groups[*g];
                let (x, name, note, (tick, color)) = match i {
                    None => {
                        let sign = if group.open { "▼" } else { "►" };
                        w.grid.text(a.x + 2, y, sign, Color::Main);
                        let on = group.items.iter().filter(|i| i.on).count();
                        let note = format!("{on} of {}   {}", group.items.len(), group.about);
                        (a.x + 4, &group.name, note, group.state())
                    }
                    Some(i) => {
                        let p = &group.items[*i];
                        let tick = if p.on {
                            ("[√]", Color::Green)
                        } else {
                            ("[ ]", Color::Grey)
                        };
                        (a.x + 8, &p.name, p.about.clone(), tick)
                    }
                };
                w.grid.text(x, y, tick, color);
                let c = match (here, i) {
                    (true, _) => Color::Light,
                    (false, None) => Color::Text,
                    (false, Some(_)) => Color::Grey,
                };
                w.grid.text(x + 4, y, name, c);
                let x = a.x + 32;
                let c = if here { Color::Text } else { Color::Grey };
                w.grid
                    .text(x, y, &cut(&note, (a.x + a.w).saturating_sub(x + 1)), c);
            }
            if rows.len() > page {
                let more = format!("{} of {}", at + 1, rows.len());
                w.grid
                    .text(a.x + a.w - more.len(), a.y + a.h, &more, Color::Grey);
            }
            w.send();
        });
        let Some(k) = key(None)? else { continue };
        let Some(&(g, item)) = rows.get(at) else {
            return Ok(true);
        };
        match k.code {
            KeyCode::Up => at = at.checked_sub(1).unwrap_or(rows.len() - 1),
            KeyCode::Down | KeyCode::Tab => at = (at + 1) % rows.len(),
            KeyCode::Home => at = 0,
            KeyCode::End => at = rows.len() - 1,
            KeyCode::Right => groups[g].open = true,
            KeyCode::Left => {
                groups[g].open = false;
                at -= item.map_or(0, |i| i + 1);
            }
            KeyCode::Char(' ') => match item {
                Some(i) => groups[g].items[i].on = !groups[g].items[i].on,
                None => groups[g].flip(),
            },
            KeyCode::Enter => return Ok(true),
            KeyCode::Esc => return Ok(false),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_wraps() {
        assert_eq!(wrap("one two three", 10), ["one two", "three"]);
        assert_eq!(wrap("  abc defghijk", 10), ["  abc", "  defghijk"]);
        assert_eq!(wrap("abcdefghijklmnop", 10), ["abcdefghij", "klmnop"]);
        assert_eq!(wrap("", 10), [""]);
        assert_eq!(clean("\x1b[1mhi\x1b[0m\tyou\x07"), "hi    you");
        assert_eq!(cut("abcdef", 4), "abc…");
    }

    #[test]
    fn groups_flip_together() {
        let pick = |on| Pick {
            name: String::new(),
            about: String::new(),
            on,
        };
        let mut g = Group {
            name: String::new(),
            about: String::new(),
            open: false,
            items: vec![pick(true), pick(false)],
        };
        assert_eq!(g.state().0, "[-]");
        g.flip();
        assert_eq!(g.state().0, "[√]");
        g.flip();
        assert_eq!(g.state().0, "[ ]");
        assert_eq!((scroll(0, 7, 5), scroll(4, 2, 5)), (3, 2));
    }
}
