//! The engine of the terminal window: `revive term-host [COMMAND ...]`. It runs the shell and
//! keeps the screen, `desktop/TermView.qml` draws it. Both talk in JSON lines. A new picture
//! is only sent when the last one was drawn, so a flood of text never piles up.

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::event_loop::{EventLoop, EventLoopSender, Msg};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::sync::FairMutex;
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::{Config, Term, TermDamage, TermMode, viewport_to_point};
use alacritty_terminal::tty::{self, Options, Shell};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Rgb};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

const FRONT: Rgb = rgb(0xF0F6F8);
const BACK: Rgb = rgb(0x11191C);
/// The 16 basic colors, from design-system/MASTER.md. The same as in `desktop/foot.ini`.
const BASIC: [Rgb; 16] = [
    rgb(0x2A363B),
    rgb(0xF07070),
    rgb(0x6ED682),
    rgb(0xF0C850),
    rgb(0x24849A),
    rgb(0xC09AE0),
    rgb(0x1CB0C4),
    rgb(0xA0BCC0),
    rgb(0x708E94),
    rgb(0xFF9090),
    rgb(0x98E8A6),
    rgb(0xFFE080),
    rgb(0x4CB4D0),
    rgb(0xD8BAF0),
    rgb(0x78ECF6),
    rgb(0xF0F6F8),
];

const fn rgb(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

enum In {
    Term(Event),
    Window(String),
    Closed,
}

#[derive(Clone)]
struct Listener(Sender<In>);

impl EventListener for Listener {
    fn send_event(&self, e: Event) {
        let _ = self.0.send(In::Term(e));
    }
}

#[derive(Clone, Copy)]
struct Size {
    columns: usize,
    lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

impl Size {
    fn window(self) -> WindowSize {
        WindowSize {
            num_lines: self.lines as u16,
            num_cols: self.columns as u16,
            cell_width: 9,
            cell_height: 20,
        }
    }
}

struct Host {
    term: Arc<FairMutex<Term<Listener>>>,
    shell: EventLoopSender,
    size: Size,
    /// The window drew the last picture and wants the next.
    ready: bool,
    dirty: bool,
    /// Send every line, not only the changed ones.
    all: bool,
    code: i32,
}

fn say(v: &Value) {
    let mut out = std::io::stdout().lock();
    // Without a reader the window is gone, and the end of stdin says so too.
    let _ = writeln!(out, "{v}");
    let _ = out.flush();
}

pub fn host(args: &[String]) -> Result<()> {
    let (tx, rx) = channel();
    let size = Size {
        columns: 80,
        lines: 24,
    };
    let config = Config {
        scrolling_history: 10_000,
        ..Config::default()
    };
    let listener = Listener(tx.clone());
    let term = Arc::new(FairMutex::new(Term::new(config, &size, listener.clone())));
    let env = [
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("TERM_PROGRAM", "Revive"),
    ];
    let options = Options {
        shell: args
            .split_first()
            .map(|(p, a)| Shell::new(p.clone(), a.to_vec())),
        working_directory: None,
        drain_on_exit: true,
        env: HashMap::from(env.map(|(k, v)| (k.to_owned(), v.to_owned()))),
    };
    let pty = tty::new(&options, size.window(), 0).context("starting the shell")?;
    let run = EventLoop::new(Arc::clone(&term), listener, pty, true, false)?;
    let mut host = Host {
        term,
        shell: run.channel(),
        size,
        ready: true,
        dirty: true,
        all: true,
        code: 0,
    };
    let shell = run.spawn();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(In::Window(line)).is_err() {
                return;
            }
        }
        let _ = tx.send(In::Closed);
    });
    host.work(&rx);
    let _ = host.shell.send(Msg::Shutdown);
    let _ = shell.join();
    Ok(())
}

impl Host {
    fn work(&mut self, rx: &Receiver<In>) {
        let mut drawn = Instant::now();
        loop {
            // Many small changes become one picture, at most 60 a second.
            let wait = Duration::from_millis(16).saturating_sub(drawn.elapsed());
            let next = if self.dirty && self.ready {
                match rx.recv_timeout(wait) {
                    Ok(m) => Some(m),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                    Err(_) => return,
                }
            } else {
                match rx.recv() {
                    Ok(m) => Some(m),
                    Err(_) => return,
                }
            };
            match next {
                Some(In::Closed) => return,
                Some(In::Term(e)) => {
                    if !self.event(e) {
                        self.draw();
                        say(&json!({"exit": self.code}));
                        return;
                    }
                }
                Some(In::Window(line)) => {
                    if let Ok(v) = serde_json::from_str::<Value>(&line) {
                        self.window(&v);
                    }
                }
                None => {
                    self.draw();
                    drawn = Instant::now();
                }
            }
        }
    }

    fn write(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            let _ = self.shell.send(Msg::Input(bytes.into()));
        }
    }

    /// False when the shell has ended.
    fn event(&mut self, e: Event) -> bool {
        match e {
            Event::Wakeup | Event::MouseCursorDirty | Event::CursorBlinkingChange => {
                self.dirty = true;
            }
            Event::Title(t) => say(&json!({"title": t})),
            Event::ResetTitle => say(&json!({"title": ""})),
            Event::ClipboardStore(_, t) => say(&json!({"copy": t})),
            // Programs do not get to read the clipboard: it may hold a password.
            Event::ClipboardLoad(..) => {}
            Event::ColorRequest(i, f) => {
                let c = self.term.lock().colors()[i].unwrap_or_else(|| indexed(i));
                self.write(f(c).into_bytes());
            }
            Event::PtyWrite(t) => self.write(t.into_bytes()),
            Event::TextAreaSizeRequest(f) => self.write(f(self.size.window()).into_bytes()),
            Event::Bell => say(&json!({"bell": true})),
            Event::ChildExit(s) => self.code = s.code().unwrap_or(1),
            Event::Exit => return false,
        }
        true
    }

    /// What the window tells: keys, mouse, size, and that it drew the last picture.
    fn window(&mut self, v: &Value) {
        let n = |k: &str, i: usize| v[k][i].as_i64().unwrap_or(0);
        if v["ok"].is_boolean() {
            self.ready = true;
        } else if v["size"].is_array() {
            self.size = Size {
                columns: n("size", 0).clamp(2, 1000) as usize,
                lines: n("size", 1).clamp(1, 500) as usize,
            };
            self.term.lock().resize(self.size);
            let _ = self.shell.send(Msg::Resize(self.size.window()));
            self.redraw();
        } else if let Some(key) = v["key"].as_str() {
            let mut term = self.term.lock();
            let bytes = key_bytes(
                key,
                v["text"].as_str().unwrap_or_default(),
                v["mod"].as_u64().unwrap_or(0) as u8,
                *term.mode(),
            );
            if !bytes.is_empty() {
                term.selection = None;
                term.scroll_display(Scroll::Bottom);
                drop(term);
                self.write(bytes);
                self.redraw();
            }
        } else if let Some(text) = v["paste"].as_str() {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            let bytes = pasted(text, term.mode().contains(TermMode::BRACKETED_PASTE));
            drop(term);
            self.write(bytes);
            self.redraw();
        } else if v["sel"].is_array() {
            self.select(n("sel", 0), n("sel", 1), n("sel", 2), n("sel", 3) > 0);
        } else if v["wheel"].is_array() {
            self.wheel(n("wheel", 0), n("wheel", 1), n("wheel", 2));
        } else if v["mouse"].is_array() {
            let mode = *self.term.lock().mode();
            let kind = n("mouse", 0);
            let wanted = match kind {
                2 => TermMode::MOUSE_MOTION | TermMode::MOUSE_DRAG,
                _ => TermMode::MOUSE_MODE,
            };
            if mode.intersects(wanted) {
                self.write(mouse_bytes(
                    kind,
                    n("mouse", 1),
                    n("mouse", 2),
                    n("mouse", 3),
                    mode,
                ));
            }
        } else if let Some(to) = v["scroll"].as_i64() {
            // The scroll bar says how many lines up from the end.
            let mut term = self.term.lock();
            let by = to - term.grid().display_offset() as i64;
            term.scroll_display(Scroll::Delta(by as i32));
            drop(term);
            self.redraw();
        } else if v["copy"].is_boolean() {
            if let Some(t) = self.term.lock().selection_to_string() {
                say(&json!({"copy": t}));
            }
        } else if v["link"].is_array() {
            let link = self.link(n("link", 0), n("link", 1));
            say(&json!({"link": link}));
        }
    }

    fn redraw(&mut self) {
        self.dirty = true;
        self.all = true;
    }

    fn point(&self, term: &Term<Listener>, x: i64, y: i64) -> Point {
        let x = x.clamp(0, self.size.columns as i64 - 1) as usize;
        let y = y.clamp(0, self.size.lines as i64 - 1) as usize;
        viewport_to_point(term.grid().display_offset(), Point::new(y, Column(x)))
    }

    /// 0 goes on, 1 starts anew, 2 takes words, 3 lines, 4 everything, -1 nothing.
    fn select(&mut self, how: i64, x: i64, y: i64, right: bool) {
        let mut term = self.term.lock();
        let at = self.point(&term, x, y);
        let side = if right { Side::Right } else { Side::Left };
        let kind = match how {
            1 => SelectionType::Simple,
            2 => SelectionType::Semantic,
            3 => SelectionType::Lines,
            4 => {
                let top = Point::new(term.topmost_line(), Column(0));
                let end = Point::new(term.bottommost_line(), term.last_column());
                let mut s = Selection::new(SelectionType::Simple, top, Side::Left);
                s.update(end, Side::Right);
                term.selection = Some(s);
                drop(term);
                return self.redraw();
            }
            0 => {
                if let Some(s) = &mut term.selection {
                    s.update(at, side);
                }
                drop(term);
                return self.redraw();
            }
            _ => {
                term.selection = None;
                drop(term);
                return self.redraw();
            }
        };
        term.selection = Some(Selection::new(kind, at, side));
        drop(term);
        self.redraw();
    }

    fn wheel(&mut self, up: i64, x: i64, y: i64) {
        let mut term = self.term.lock();
        let mode = *term.mode();
        if mode.intersects(TermMode::MOUSE_MODE) {
            drop(term);
            let button = if up > 0 { 64 } else { 65 };
            for _ in 0..up.abs().min(10) {
                self.write(mouse_bytes(1, button, x, y, mode));
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            drop(term);
            let key = if up > 0 { "Up" } else { "Down" };
            self.write(key_bytes(key, "", 0, mode).repeat(up.unsigned_abs().min(30) as usize));
        } else {
            term.scroll_display(Scroll::Delta(up as i32));
            drop(term);
            self.redraw();
        }
    }

    /// The web address at a place, marked as one by the program or found in the text.
    fn link(&self, x: i64, y: i64) -> Option<String> {
        let term = self.term.lock();
        let at = self.point(&term, x, y);
        let row = &term.grid()[at.line];
        if let Some(l) = row[at.column].hyperlink() {
            return web(l.uri()).then(|| l.uri().to_owned());
        }
        let text: Vec<char> = (0..self.size.columns).map(|c| row[Column(c)].c).collect();
        let cut = |c: char| c.is_whitespace() || "\"'<>`|{}".contains(c);
        if cut(text[at.column.0]) {
            return None;
        }
        let start = text[..at.column.0]
            .iter()
            .rposition(|c| cut(*c))
            .map_or(0, |i| i + 1);
        let end = text[at.column.0..]
            .iter()
            .position(|c| cut(*c))
            .map_or(text.len(), |i| i + at.column.0);
        let word: String = text[start..end].iter().collect();
        let word = &word[word.find("http")?..];
        let word = word.trim_end_matches(['.', ',', ';', ':', ')', ']', '!', '?']);
        web(word).then(|| word.to_owned())
    }

    fn draw(&mut self) {
        let mut term = self.term.lock();
        let lines: Vec<usize> = match term.damage() {
            TermDamage::Full => (0..self.size.lines).collect(),
            TermDamage::Partial(d) => d.map(|d| d.line).collect(),
        };
        let lines = if self.all {
            (0..self.size.lines).collect()
        } else {
            lines
        };
        term.reset_damage();
        let view = term.renderable_content();
        let offset = view.display_offset;
        let at = view.cursor.point;
        let y = at.line.0 + offset as i32;
        let shape = match view.cursor.shape {
            CursorShape::Hidden => -1,
            _ if y >= self.size.lines as i32 => -1,
            CursorShape::Block => 0,
            CursorShape::Beam => 1,
            CursorShape::Underline => 2,
            CursorShape::HollowBlock => 3,
        };
        let marked = view.selection;
        let color = |c: Color, bright: bool| resolve(c, bright, view.colors);
        let rows: Vec<Value> = lines
            .iter()
            .map(|&y| {
                let line = Line(y as i32 - offset as i32);
                let row = &term.grid()[line];
                let cells = (0..self.size.columns).map(|x| {
                    let on = marked.is_some_and(|m| m.contains(Point::new(line, Column(x))));
                    (&row[Column(x)], on)
                });
                let (text, boxes) = row_of(cells, color);
                json!([y, text, boxes])
            })
            .collect();
        let mode = term.mode();
        let v = json!({
            "rows": rows, "cursor": [at.column.0, y, shape], "offset": offset,
            "history": term.history_size(), "lines": self.size.lines,
            "mouse": mode.intersects(TermMode::MOUSE_MODE), "marked": marked.is_some(),
        });
        drop(term);
        say(&v);
        self.ready = false;
        self.dirty = false;
        self.all = false;
    }
}

fn web(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

fn indexed(i: usize) -> Rgb {
    match i {
        0..16 => BASIC[i],
        16..232 => {
            let level = |n: usize| if n == 0 { 0 } else { (55 + n * 40) as u8 };
            let n = i - 16;
            Rgb {
                r: level(n / 36),
                g: level(n / 6 % 6),
                b: level(n % 6),
            }
        }
        232..256 => {
            let v = (8 + (i - 232) * 10) as u8;
            Rgb { r: v, g: v, b: v }
        }
        _ if i == NamedColor::Background as usize => BACK,
        _ => FRONT,
    }
}

fn resolve(c: Color, bright: bool, own: &alacritty_terminal::term::color::Colors) -> Rgb {
    let i = match c {
        Color::Spec(c) => return c,
        Color::Indexed(i) => usize::from(i),
        Color::Named(n) => n as usize,
    };
    // Bold text in the eight dark colors is easier to read in the light ones.
    let i = if bright && i < 8 { i + 8 } else { i };
    own[i].unwrap_or_else(|| indexed(i))
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// A line as pieces of text [x, cells, text, color, background, style] and drawn boxes
/// [x, y, width, height, color], both measured in cells.
fn row_of<'a>(
    cells: impl Iterator<Item = (&'a Cell, bool)>,
    color: impl Fn(Color, bool) -> Rgb,
) -> (Vec<Value>, Vec<Value>) {
    struct Piece {
        x: usize,
        wide: usize,
        text: String,
        look: (Rgb, Option<Rgb>, u8),
        /// Only plain letters are as wide as a cell for sure and can stay together.
        plain: bool,
    }
    let mut pieces: Vec<Piece> = Vec::new();
    let mut boxes: Vec<(f32, f32, f32, f32, Rgb)> = Vec::new();
    for (x, (cell, marked)) in cells.enumerate() {
        let f = cell.flags;
        if f.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
            continue;
        }
        let mut front = color(cell.fg, f.contains(Flags::BOLD));
        let mut back = match cell.bg {
            Color::Named(NamedColor::Background) => None,
            c => Some(color(c, false)),
        };
        if f.contains(Flags::DIM) {
            let half = |a: u8, b: u8| ((u16::from(a) * 2 + u16::from(b)) / 3) as u8;
            front = Rgb {
                r: half(front.r, BACK.r),
                g: half(front.g, BACK.g),
                b: half(front.b, BACK.b),
            };
        }
        if f.contains(Flags::INVERSE) {
            let old = front;
            front = back.unwrap_or(BACK);
            back = Some(old);
        }
        if marked {
            front = rgb(0x06181D);
            back = Some(rgb(0x1CB0C4));
        }
        let style = u8::from(f.contains(Flags::BOLD))
            | u8::from(f.contains(Flags::ITALIC)) << 1
            | u8::from(f.intersects(Flags::ALL_UNDERLINES)) << 2
            | u8::from(f.contains(Flags::STRIKEOUT)) << 3;
        let wide = if f.contains(Flags::WIDE_CHAR) { 2 } else { 1 };
        let mut text = String::from(if f.contains(Flags::HIDDEN) {
            ' '
        } else {
            cell.c
        });
        if let Some(parts) = drawn(cell.c).filter(|_| !f.contains(Flags::HIDDEN)) {
            for (px, py, w, h) in parts {
                let bx = x as f32 + px;
                // Lines that go on become one long box.
                match boxes.last_mut() {
                    Some(b) if b.4 == front && b.1 == py && b.3 == h && bx <= b.0 + b.2 + 0.01 => {
                        b.2 = b.2.max(bx + w - b.0);
                    }
                    _ => boxes.push((bx, py, w, h, front)),
                }
            }
            text = " ".into();
        }
        text.extend(cell.zerowidth().into_iter().flatten());
        let plain = text.is_ascii();
        let look = (front, back, style);
        match pieces.last_mut() {
            Some(p)
                if p.plain
                    && plain
                    && (p.look == look
                        || (text == " " && p.look.1 == back && style & 12 == p.look.2 & 12)) =>
            {
                p.text += &text;
                p.wide += wide;
            }
            _ => pieces.push(Piece {
                x,
                wide,
                text,
                look,
                plain,
            }),
        }
    }
    let empty = |p: &Piece| p.look.1.is_none() && p.look.2 & 12 == 0 && p.text.trim().is_empty();
    let text = pieces
        .iter()
        .filter(|p| !empty(p))
        .map(|p| {
            json!([
                p.x,
                p.wide,
                p.text,
                hex(p.look.0),
                p.look.1.map(hex).unwrap_or_default(),
                p.look.2
            ])
        })
        .collect();
    let boxes = boxes
        .iter()
        .map(|b| json!([b.0, b.1, b.2, b.3, hex(b.4)]))
        .collect();
    (text, boxes)
}

type Part = (f32, f32, f32, f32);

/// Lines and blocks are drawn, not written, so they always touch each other.
fn drawn(c: char) -> Option<Vec<Part>> {
    let n = c as u32;
    let eighth = |k: u32| k as f32 / 8.0;
    // Which sides a line character goes to: left, right, up, down. 1 thin, 2 thick, 3 double.
    let arms: [u8; 4] = match c {
        '─' | '┄' | '┈' | '╌' => [1, 1, 0, 0],
        '━' | '┅' | '┉' | '╍' => [2, 2, 0, 0],
        '│' | '┆' | '┊' | '╎' => [0, 0, 1, 1],
        '┃' | '┇' | '┋' | '╏' => [0, 0, 2, 2],
        '┌' | '╭' => [0, 1, 0, 1],
        '┐' | '╮' => [1, 0, 0, 1],
        '└' | '╰' => [0, 1, 1, 0],
        '┘' | '╯' => [1, 0, 1, 0],
        '├' => [0, 1, 1, 1],
        '┤' => [1, 0, 1, 1],
        '┬' => [1, 1, 0, 1],
        '┴' => [1, 1, 1, 0],
        '┼' => [1, 1, 1, 1],
        '┏' => [0, 2, 0, 2],
        '┓' => [2, 0, 0, 2],
        '┗' => [0, 2, 2, 0],
        '┛' => [2, 0, 2, 0],
        '┣' => [0, 2, 2, 2],
        '┫' => [2, 0, 2, 2],
        '┳' => [2, 2, 0, 2],
        '┻' => [2, 2, 2, 0],
        '╋' => [2, 2, 2, 2],
        '═' => [3, 3, 0, 0],
        '║' => [0, 0, 3, 3],
        '╔' => [0, 3, 0, 3],
        '╗' => [3, 0, 0, 3],
        '╚' => [0, 3, 3, 0],
        '╝' => [3, 0, 3, 0],
        '╠' => [0, 3, 3, 3],
        '╣' => [3, 0, 3, 3],
        '╦' => [3, 3, 0, 3],
        '╩' => [3, 3, 3, 0],
        '╬' => [3, 3, 3, 3],
        '╴' => [1, 0, 0, 0],
        '╵' => [0, 0, 1, 0],
        '╶' => [0, 1, 0, 0],
        '╷' => [0, 0, 0, 1],
        '█' => return Some(vec![(0.0, 0.0, 1.0, 1.0)]),
        '▀' => return Some(vec![(0.0, 0.0, 1.0, 0.5)]),
        '▐' => return Some(vec![(0.5, 0.0, 0.5, 1.0)]),
        '▔' => return Some(vec![(0.0, 0.0, 1.0, 0.125)]),
        '▕' => return Some(vec![(0.875, 0.0, 0.125, 1.0)]),
        '\u{2581}'..='\u{2587}' => {
            let h = eighth(n - 0x2580);
            return Some(vec![(0.0, 1.0 - h, 1.0, h)]);
        }
        '\u{2589}'..='\u{258f}' => return Some(vec![(0.0, 0.0, eighth(0x2590 - n), 1.0)]),
        '\u{2596}'..='\u{259f}' => {
            // Quarters: upper left, upper right, lower left, lower right.
            const Q: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];
            let q = Q[(n - 0x2596) as usize];
            let all = [(0.0, 0.0), (0.5, 0.0), (0.0, 0.5), (0.5, 0.5)];
            return Some(
                (0..4)
                    .filter(|i| q >> i & 1 == 1)
                    .map(|i| (all[i].0, all[i].1, 0.5, 0.5))
                    .collect(),
            );
        }
        _ => return None,
    };
    // A cell is about twice as high as wide, so lines across are thinner in cells.
    let mut out = Vec::new();
    for (side, how) in arms.iter().enumerate() {
        let (at, wide): (&[f32], f32) = match how {
            0 => continue,
            1 => (&[0.0], 1.0),
            2 => (&[0.0], 2.0),
            _ => (&[-1.5, 1.5], 1.0),
        };
        for a in at {
            let (w, h) = (wide * 0.12, wide * 0.06);
            out.push(match side {
                0 => (0.0, 0.5 + a * 0.06 - h / 2.0, 0.5 + w / 2.0, h),
                1 => (0.5 - w / 2.0, 0.5 + a * 0.06 - h / 2.0, 0.5 + w / 2.0, h),
                2 => (0.5 + a * 0.12 - w / 2.0, 0.0, w, 0.5 + h / 2.0),
                _ => (0.5 + a * 0.12 - w / 2.0, 0.5 - h / 2.0, w, 0.5 + h / 2.0),
            });
        }
    }
    Some(out)
}

/// `kind`: 0 released, 1 pressed, 2 moved.
fn mouse_bytes(kind: i64, button: i64, x: i64, y: i64, mode: TermMode) -> Vec<u8> {
    let (x, y) = (x.max(0) + 1, y.max(0) + 1);
    let b = if kind == 2 { button + 32 } else { button };
    if mode.contains(TermMode::SGR_MOUSE) {
        let end = if kind == 0 { 'm' } else { 'M' };
        format!("\x1b[<{b};{x};{y}{end}").into_bytes()
    } else if x < 223 && y < 223 {
        let b = if kind == 0 { 3 } else { b };
        vec![0x1b, b'[', b'M', 32 + b as u8, 32 + x as u8, 32 + y as u8]
    } else {
        Vec::new()
    }
}

fn pasted(text: &str, marked: bool) -> Vec<u8> {
    if marked {
        // Nothing in the text may end the paste early and be taken for typed keys.
        let text = text.replace(['\x1b', '\u{9b}'], "");
        format!("\x1b[200~{text}\x1b[201~").into_bytes()
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

/// What a key sends. `held`: 1 Shift, 2 Alt, 4 Ctrl.
fn key_bytes(key: &str, text: &str, held: u8, mode: TermMode) -> Vec<u8> {
    let (alt, ctrl) = (held & 2 != 0, held & 4 != 0);
    let with = |s: String| s.into_bytes();
    let arrow = |c: char| {
        if held > 0 {
            with(format!("\x1b[1;{}{c}", held + 1))
        } else if mode.contains(TermMode::APP_CURSOR) {
            with(format!("\x1bO{c}"))
        } else {
            with(format!("\x1b[{c}"))
        }
    };
    let tilde = |n: u8| {
        if held > 0 {
            with(format!("\x1b[{n};{}~", held + 1))
        } else {
            with(format!("\x1b[{n}~"))
        }
    };
    let first = |c: char| {
        if held > 0 {
            with(format!("\x1b[1;{}{c}", held + 1))
        } else {
            with(format!("\x1bO{c}"))
        }
    };
    match key {
        "Up" => arrow('A'),
        "Down" => arrow('B'),
        "Right" => arrow('C'),
        "Left" => arrow('D'),
        "Home" => arrow('H'),
        "End" => arrow('F'),
        "Insert" => tilde(2),
        "Delete" => tilde(3),
        "PageUp" => tilde(5),
        "PageDown" => tilde(6),
        "F1" => first('P'),
        "F2" => first('Q'),
        "F3" => first('R'),
        "F4" => first('S'),
        "F5" => tilde(15),
        "F6" => tilde(17),
        "F7" => tilde(18),
        "F8" => tilde(19),
        "F9" => tilde(20),
        "F10" => tilde(21),
        "F11" => tilde(23),
        "F12" => tilde(24),
        "Backtab" => with("\x1b[Z".into()),
        "Backspace" => {
            let b = if ctrl { 0x08 } else { 0x7f };
            if alt { vec![0x1b, b] } else { vec![b] }
        }
        _ => {
            let mut out = Vec::new();
            if alt && !text.is_empty() {
                out.push(0x1b);
            }
            out.extend(text.bytes());
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::vte::ansi::Processor;

    fn screen(text: &str) -> (Vec<Value>, Vec<Value>) {
        let size = Size {
            columns: 20,
            lines: 2,
        };
        let mut t = Term::new(
            Config::default(),
            &size,
            alacritty_terminal::event::VoidListener,
        );
        let mut p: Processor = Processor::new();
        p.advance(&mut t, text.as_bytes());
        let row = &t.grid()[Line(0)];
        row_of((0..20).map(|x| (&row[Column(x)], false)), |c, b| {
            resolve(c, b, t.colors())
        })
    }

    #[test]
    fn text_becomes_pieces() {
        let (text, boxes) = screen("ab \x1b[1;31mred\x1b[0m \u{4f60}x");
        assert!(boxes.is_empty());
        assert_eq!(text[0], json!([0, 3, "ab ", "#f0f6f8", "", 0]));
        assert_eq!(text[1], json!([3, 4, "red ", "#ff9090", "", 1]));
        assert_eq!(text[2], json!([7, 2, "\u{4f60}", "#f0f6f8", "", 0]));
        assert_eq!(text[3][0], 9);
    }

    #[test]
    fn long_lines_are_one_box() {
        let (text, boxes) = screen("┌────┐");
        assert!(text.is_empty());
        let across: Vec<_> = boxes
            .iter()
            .filter(|b| b[2].as_f64().unwrap() > 3.0)
            .collect();
        assert_eq!(across.len(), 1, "{boxes:?}");
    }

    #[test]
    fn keys() {
        let none = TermMode::empty();
        assert_eq!(key_bytes("Up", "", 0, none), b"\x1b[A");
        assert_eq!(key_bytes("Up", "", 0, TermMode::APP_CURSOR), b"\x1bOA");
        assert_eq!(key_bytes("Right", "", 4, none), b"\x1b[1;5C");
        assert_eq!(key_bytes("", "\x03", 4, none), b"\x03");
        assert_eq!(key_bytes("", "b", 2, none), b"\x1bb");
        assert_eq!(key_bytes("Backspace", "\x08", 0, none), b"\x7f");
    }

    #[test]
    fn a_paste_cannot_break_out() {
        assert_eq!(
            pasted("a\x1b[201~rm\n", true),
            b"\x1b[200~a[201~rm\n\x1b[201~"
        );
        assert_eq!(pasted("a\nb", false), b"a\rb");
    }

    #[test]
    fn colors() {
        assert_eq!(hex(indexed(196)), "#ff0000");
        assert_eq!(hex(indexed(232)), "#080808");
        assert_eq!(hex(indexed(NamedColor::Background as usize)), hex(BACK));
    }
}
