//! A grid of colored characters that only sends what changed to the terminal, and the
//! font and colors of the PC's own text screen.

use std::fs;
use std::io::{self, Write};
use std::os::fd::RawFd;
use std::path::Path;

/// The first eight can also be backgrounds: the text screen knows no more than that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Color {
    Back,
    Panel,
    Shade,
    Line,
    Main,
    Light,
    Text,
    Grey,
    Dim,
    Yellow,
    Red,
    Green,
}

use Color::*;

pub const COLORS: [(Color, [u8; 3]); 12] = [
    (Back, [8, 12, 16]),
    (Panel, [12, 20, 26]),
    (Shade, [14, 52, 62]),
    (Line, [24, 120, 136]),
    (Main, [28, 176, 196]),
    (Light, [120, 236, 246]),
    (Text, [232, 240, 242]),
    (Grey, [136, 152, 158]),
    (Dim, [70, 86, 92]),
    (Yellow, [240, 200, 80]),
    (Red, [236, 96, 96]),
    (Green, [110, 214, 130]),
];

impl Color {
    pub fn rgb(self) -> [u8; 3] {
        COLORS[self as usize].1
    }
}

/// What the terminal can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The PC's own text screen: 16 colors, which we choose.
    Console,
    /// A terminal window with full color.
    Window,
    /// A terminal window with 256 colors.
    Simple,
}

impl Kind {
    pub fn of(fd: RawFd) -> Self {
        // sudo puts a layer in between, but the text screen behind it is the same.
        if is_console(fd) || std::env::var("TERM").is_ok_and(|t| t == "linux") {
            Self::Console
        } else if std::env::var("COLORTERM").is_ok_and(|c| c == "truecolor" || c == "24bit") {
            Self::Window
        } else {
            Self::Simple
        }
    }

    fn code(self, c: Color, back: bool) -> String {
        let (n, [r, g, b]) = (c as u8, c.rgb());
        match (self, back) {
            (Self::Console, false) if n < 8 => format!("{}", 30 + n),
            (Self::Console, false) => format!("{}", 82 + n),
            (Self::Console, true) => format!("{}", 40 + n.min(7)),
            (Self::Window, _) => format!("{};2;{r};{g};{b}", if back { 48 } else { 38 }),
            (Self::Simple, _) => {
                // The 6x6x6 color cube starts at 16; dark greys at 232.
                let six = |v: u8| if v < 48 { 0 } else { (u16::from(v) - 35) / 40 };
                let n = if r.max(g).max(b) < 40 {
                    232 + u16::from(g) / 10
                } else {
                    16 + 36 * six(r) + 6 * six(g) + six(b)
                };
                format!("{};5;{n}", if back { 48 } else { 38 })
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Cell {
    c: char,
    fore: Color,
    back: Color,
}

const EMPTY: Cell = Cell {
    c: ' ',
    fore: Text,
    back: Back,
};

pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub kind: Kind,
    now: Vec<Cell>,
    shown: Option<Vec<Cell>>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize, kind: Kind) -> Self {
        Self {
            cols,
            rows,
            kind,
            now: vec![EMPTY; cols * rows],
            shown: None,
        }
    }

    pub fn clear(&mut self) {
        self.now.fill(EMPTY);
    }

    /// Makes the next `changes` send everything again.
    pub fn forget(&mut self) {
        self.shown = None;
    }

    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, back: Color) {
        for row in y..(y + h).min(self.rows) {
            for col in x..(x + w).min(self.cols) {
                self.now[row * self.cols + col] = Cell { back, ..EMPTY };
            }
        }
    }

    /// Writes text over whatever background is there. Returns the column after it.
    pub fn text(&mut self, x: usize, y: usize, text: &str, fore: Color) -> usize {
        let mut col = x;
        for c in text.chars() {
            if y < self.rows && col < self.cols {
                let cell = &mut self.now[y * self.cols + col];
                (cell.c, cell.fore) = (if c.is_control() { ' ' } else { c }, fore);
            }
            col += 1;
        }
        col
    }

    /// Two dots above each other, which must both be background colors.
    pub fn dots(&mut self, x: usize, y: usize, top: Color, bottom: Color) {
        if y < self.rows && x < self.cols {
            self.now[y * self.cols + x] = if top == bottom {
                Cell { back: top, ..EMPTY }
            } else {
                Cell {
                    c: '▀',
                    fore: top,
                    back: bottom,
                }
            };
        }
    }

    pub fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, fore: Color) {
        let line = "─".repeat(w.saturating_sub(2));
        self.text(x, y, &format!("╭{line}╮"), fore);
        for row in y + 1..y + h - 1 {
            self.text(x, row, "│", fore);
            self.text(x + w - 1, row, "│", fore);
        }
        self.text(x, y + h - 1, &format!("╰{line}╯"), fore);
    }

    /// The bytes that bring the terminal up to date.
    pub fn changes(&mut self) -> Vec<u8> {
        let mut s = String::new();
        if self.shown.is_none() {
            s += "\x1b[0m\x1b[2J";
        }
        let mut style = None;
        for row in 0..self.rows {
            let mut at = usize::MAX;
            for col in 0..self.cols {
                let i = row * self.cols + col;
                let cell = self.now[i];
                // The very last cell would make some terminals scroll.
                if self.shown.as_ref().is_some_and(|o| o[i] == cell) || i + 1 == self.now.len() {
                    continue;
                }
                if at != col {
                    s += &format!("\x1b[{};{}H", row + 1, col + 1);
                }
                if style != Some((cell.fore, cell.back)) {
                    style = Some((cell.fore, cell.back));
                    // The bright colors stay on in the text screen unless they are reset.
                    s += &format!(
                        "\x1b[0;{};{}m",
                        self.kind.code(cell.fore, false),
                        self.kind.code(cell.back, true)
                    );
                }
                s.push(cell.c);
                at = col + 1;
            }
        }
        if !s.is_empty() {
            s += "\x1b[0m";
        }
        self.shown = Some(self.now.clone());
        s.into_bytes()
    }
}

/// Columns and rows of a terminal, or `None` if it does not say.
pub fn size(fd: RawFd) -> Option<(usize, usize)> {
    // SAFETY: winsize is plain data and the kernel fills it in.
    let w = unsafe {
        let mut w: libc::winsize = std::mem::zeroed();
        (libc::ioctl(fd, libc::TIOCGWINSZ as _, &mut w) == 0).then_some(w)?
    };
    (w.ws_col > 0 && w.ws_row > 0).then_some((w.ws_col.into(), w.ws_row.into()))
}

pub fn is_console(fd: RawFd) -> bool {
    const KDGKBTYPE: u64 = 0x4B33;
    let mut kind = 0u8;
    // SAFETY: the kernel writes one byte.
    unsafe { libc::ioctl(fd, KDGKBTYPE as _, &mut kind) == 0 }
}

fn palette(colors: impl Iterator<Item = [u8; 3]>) -> String {
    colors
        .enumerate()
        .map(|(i, [r, g, b])| format!("\x1b]P{i:X}{r:02x}{g:02x}{b:02x}"))
        .collect()
}

/// Our colors, for the PC's own text screen only: other terminals do not understand this.
pub fn colors() -> Vec<u8> {
    palette(COLORS.iter().map(|c| c.1)).into_bytes()
}

/// The usual 16 colors, but all of them readable on the dark background.
const USUAL: [[u8; 3]; 16] = [
    [8, 12, 16],
    [222, 84, 84],
    [96, 196, 118],
    [222, 180, 70],
    [92, 148, 232],
    [190, 124, 214],
    [28, 176, 196],
    [204, 214, 218],
    [104, 122, 130],
    [246, 120, 120],
    [134, 226, 152],
    [248, 214, 110],
    [132, 180, 250],
    [216, 160, 236],
    [120, 236, 246],
    [240, 246, 248],
];

/// Gives the text screen back to normal programs: usual colors, visible cursor, empty.
pub fn normal() -> Vec<u8> {
    let mut s = palette(USUAL.into_iter());
    s += "\x1b[0m\x1b[?25h\x1b[2J\x1b[H";
    s.into_bytes()
}

const FONTS: [(usize, usize, &[u8]); 3] = [
    (8, 16, include_bytes!("font/16.bin")),
    (12, 24, include_bytes!("font/24.bin")),
    (16, 32, include_bytes!("font/32.bin")),
];

/// The largest font, and how often to double it, that leaves enough room.
fn best_font(wide: usize, high: usize) -> (usize, usize) {
    let mut best = (0, 1);
    let mut tallest = 0;
    for double in 1..=2 {
        for (i, (w, h, _)) in FONTS.iter().enumerate() {
            let (w, h) = (w * double, h * double);
            if wide / w >= 100 && high / h >= 30 && h > tallest {
                (best, tallest) = ((i, double), h);
            }
        }
    }
    best
}

/// Makes every dot of a glyph twice as wide and twice as high.
fn doubled(glyph: &[u8], stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(glyph.len() * 4);
    for row in glyph.chunks(stride) {
        let mut wide = Vec::with_capacity(stride * 2);
        for b in row {
            let mut v = 0u16;
            for bit in 0..8 {
                if b >> bit & 1 == 1 {
                    v |= 3 << (bit * 2);
                }
            }
            wide.extend(v.to_be_bytes());
        }
        out.extend(&wide);
        out.extend(&wide);
    }
    out
}

/// Loads a font that is easy to read on this screen. Does nothing where that is impossible.
pub fn readable_font(fd: RawFd) {
    let text = fs::read_to_string("/sys/class/graphics/fb0/virtual_size").unwrap_or_default();
    let Some((w, h)) = text
        .trim()
        .split_once(',')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
    else {
        return;
    };
    let (i, double) = best_font(w, h);
    let (fw, fh, data) = FONTS[i];
    let (chars, glyphs) = data.split_at(512);
    let stride = fw.div_ceil(8);
    let (width, height) = (fw * double, fh * double);
    // The kernel keeps 32 rows per glyph up to that height, and exactly the height above it.
    let slot = width.div_ceil(8) * height.max(32);
    let mut buffer = Vec::with_capacity(slot * 256);
    for g in glyphs.chunks(stride * fh) {
        let mut g = if double == 2 {
            doubled(g, stride)
        } else {
            g.to_vec()
        };
        g.resize(slot, 0);
        buffer.extend(g);
    }
    set_font(fd, width, height, &mut buffer, chars);
}

fn set_font(fd: RawFd, width: usize, height: usize, glyphs: &mut [u8], chars: &[u8]) {
    #[repr(C)]
    struct FontOp {
        op: u32,
        flags: u32,
        width: u32,
        height: u32,
        count: u32,
        data: *mut u8,
    }
    #[repr(C)]
    struct Pair {
        unicode: u16,
        glyph: u16,
    }
    #[repr(C)]
    struct Map {
        count: u16,
        pairs: *mut Pair,
    }
    #[repr(C)]
    struct Clear {
        size: u16,
        step: u16,
        level: u16,
    }
    const KDFONTOP: u64 = 0x4B72;
    const PIO_UNIMAPCLR: u64 = 0x4B68;
    const PIO_UNIMAP: u64 = 0x4B67;
    let (tall, op) = if height > 32 { (height, 4) } else { (32, 0) };
    debug_assert_eq!(glyphs.len(), 256 * width.div_ceil(8) * tall);
    let mut font = FontOp {
        op,
        flags: 0,
        width: width as u32,
        height: height as u32,
        count: 256,
        data: glyphs.as_mut_ptr(),
    };
    let mut pairs: Vec<Pair> = chars
        .as_chunks::<2>()
        .0
        .iter()
        .zip(0u16..)
        .map(|(b, glyph)| Pair {
            unicode: u16::from_le_bytes(*b),
            glyph,
        })
        .filter(|p| p.unicode != 0)
        .collect();
    let mut map = Map {
        count: pairs.len() as u16,
        pairs: pairs.as_mut_ptr(),
    };
    let mut clear = Clear {
        size: 0,
        step: 0,
        level: 0,
    };
    // SAFETY: the structures match the kernel's, and the buffers live through the calls.
    unsafe {
        if libc::ioctl(fd, KDFONTOP as _, &mut font) == 0 {
            libc::ioctl(fd, PIO_UNIMAPCLR as _, &mut clear);
            libc::ioctl(fd, PIO_UNIMAP as _, &mut map);
        }
    }
}

/// Writes everything, also when the terminal takes it in small pieces.
pub fn send(bytes: &[u8]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    out.write_all(bytes)?;
    out.flush()
}

pub fn has_screen() -> bool {
    Path::new("/sys/class/graphics/fb0").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_fit_the_screen() {
        for (w, h) in [
            (800, 600),
            (1024, 768),
            (1280, 800),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3840, 2160),
        ] {
            let (i, d) = best_font(w, h);
            let (cols, rows) = (w / (FONTS[i].0 * d), h / (FONTS[i].1 * d));
            assert!(
                (100..=240).contains(&cols) && rows >= 30,
                "{w}x{h}: {cols}x{rows}"
            );
        }
        assert_eq!(best_font(1920, 1080), (2, 1));
        assert_eq!(best_font(3840, 2160), (2, 2));
    }

    #[test]
    fn fonts_are_complete() {
        for (w, h, data) in FONTS {
            assert_eq!(data.len(), 512 + 256 * w.div_ceil(8) * h);
            for c in "AZaz09─│╭╮╰╯▀█√".chars() {
                let want = (c as u16).to_le_bytes();
                assert!(data[..512].chunks(2).any(|p| p == want), "{c}");
            }
        }
        assert_eq!(doubled(&[0b1010_0000], 1), [0xcc, 0, 0xcc, 0]);
    }

    #[test]
    fn only_changes_are_sent() {
        let mut g = Grid::new(20, 5, Kind::Console);
        g.text(2, 1, "hello", Text);
        assert!(!g.changes().is_empty());
        assert!(g.changes().is_empty());
        g.text(2, 1, "hallo", Text);
        let s = String::from_utf8(g.changes()).unwrap();
        assert_eq!(s, "\x1b[2;4H\x1b[0;36;40ma\x1b[0m");
    }
}
