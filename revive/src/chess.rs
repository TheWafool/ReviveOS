//! Chess: the rules, and a computer player for three strengths. The window (chess.qml) sends a
//! line for each question and gets one line of JSON back:
//!   look MOVE...          the position after these moves, and what may be played
//!   think LEVEL MOVE...   the computer's move; LEVEL is 1, 2 or 3
//!   rate MOVE...          who is better, and the best move

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};

// Squares are numbered 0 (a1) to 127 with a gap of 8 after each row, so leaving the board shows
// in a single bit. Pieces are 1 to 6, black ones negative.
const P: i8 = 1;
const N: i8 = 2;
const B: i8 = 3;
const R: i8 = 4;
const Q: i8 = 5;
const K: i8 = 6;
const KNIGHT: [i32; 8] = [33, 31, 18, 14, -33, -31, -18, -14];
const KING: [i32; 8] = [1, -1, 16, -16, 17, 15, -17, -15];
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const MATE: i32 = 30_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Move {
    from: u8,
    to: u8,
    /// The piece a pawn becomes, or 0.
    new: i8,
}

#[derive(Clone)]
pub struct Board {
    at: [i8; 128],
    white: bool,
    /// Who may still castle: 1 and 2 are white's short and long side, 4 and 8 black's.
    castle: u8,
    /// The square a pawn has just jumped over.
    passed: Option<u8>,
    /// Half moves since a pawn moved or something was taken.
    quiet: u32,
    number: u32,
    kings: [u8; 2],
}

fn on_board(sq: i32) -> bool {
    sq & 0x88 == 0
}

fn name(sq: u8) -> String {
    format!(
        "{}{}",
        char::from(b'a' + (sq & 7)),
        char::from(b'1' + (sq >> 4))
    )
}

fn square(s: &[u8]) -> Option<u8> {
    let (x, y) = (s.first()?.checked_sub(b'a')?, s.get(1)?.checked_sub(b'1')?);
    (x < 8 && y < 8).then_some(y * 16 + x)
}

fn letter(p: i8) -> char {
    let c = [' ', 'P', 'N', 'B', 'R', 'Q', 'K'][usize::from(p.unsigned_abs())];
    if p < 0 { c.to_ascii_lowercase() } else { c }
}

impl Move {
    fn text(self) -> String {
        let end = if self.new == 0 {
            String::new()
        } else {
            letter(-self.new.abs()).to_string()
        };
        name(self.from) + &name(self.to) + &end
    }
}

impl Board {
    pub fn read(fen: &str) -> Result<Self> {
        let mut b = Self {
            at: [0; 128],
            white: true,
            castle: 0,
            passed: None,
            quiet: 0,
            number: 1,
            kings: [255; 2],
        };
        let f: Vec<&str> = fen.split_whitespace().collect();
        ensure!(f.len() >= 4, "not a chess position");
        let (mut x, mut y) = (0u8, 7u8);
        for c in f[0].chars() {
            match c {
                '/' => (x, y) = (0, y.checked_sub(1).context("too many rows")?),
                '1'..='8' => x += c as u8 - b'0',
                _ => {
                    let kind = " PNBRQK"
                        .find(c.to_ascii_uppercase())
                        .context("an unknown piece")? as i8;
                    ensure!(x < 8, "a row is too long");
                    let sq = y * 16 + x;
                    b.at[usize::from(sq)] = if c.is_ascii_lowercase() { -kind } else { kind };
                    if kind == K {
                        b.kings[usize::from(c == 'k')] = sq;
                    }
                    x += 1;
                }
            }
        }
        ensure!(!b.kings.contains(&255), "a king is missing");
        b.white = f[1] == "w";
        for (bit, c) in [(1, 'K'), (2, 'Q'), (4, 'k'), (8, 'q')] {
            if f[2].contains(c) {
                b.castle |= bit;
            }
        }
        b.passed = square(f[3].as_bytes());
        b.quiet = f.get(4).and_then(|n| n.parse().ok()).unwrap_or(0);
        b.number = f.get(5).and_then(|n| n.parse().ok()).unwrap_or(1);
        Ok(b)
    }

    fn piece(&self, sq: i32) -> i8 {
        self.at[sq as usize & 127]
    }

    fn side(&self) -> i8 {
        if self.white { 1 } else { -1 }
    }

    /// True if `by` (1 white, -1 black) could take on this square.
    fn attacked(&self, sq: u8, by: i8) -> bool {
        let sq = i32::from(sq);
        let from = |d: i32, p: i8| on_board(sq + d) && self.piece(sq + d) == p * by;
        let down = -16 * i32::from(by);
        if from(down + 1, P) || from(down - 1, P) {
            return true;
        }
        if KNIGHT.iter().any(|d| from(*d, N)) || KING.iter().any(|d| from(*d, K)) {
            return true;
        }
        KING.iter().enumerate().any(|(i, d)| {
            let mut at = sq + d;
            while on_board(at) {
                let p = self.piece(at) * by;
                if p != 0 {
                    return p == Q || p == if i < 4 { R } else { B };
                }
                at += d;
            }
            false
        })
    }

    pub fn check(&self) -> bool {
        self.attacked(self.kings[usize::from(!self.white)], -self.side())
    }

    /// Moves that follow how pieces go, without asking if the own king is safe afterwards.
    fn raw(&self, only_takes: bool, out: &mut Vec<Move>) {
        let me = self.side();
        let mut add = |from: i32, to: i32, new: i8| {
            out.push(Move {
                from: from as u8,
                to: to as u8,
                new,
            });
        };
        for from in 0..128i32 {
            if !on_board(from) {
                continue;
            }
            let p = self.piece(from) * me;
            if p <= 0 {
                continue;
            }
            if p == P {
                let up = 16 * i32::from(me);
                let last = if me > 0 { 7 } else { 0 };
                let mut pawn = |to: i32, takes: bool| {
                    if to >> 4 == last {
                        for new in [Q, R, B, N] {
                            add(from, to, new);
                        }
                    } else if takes || !only_takes {
                        add(from, to, 0);
                    }
                };
                for d in [up - 1, up + 1] {
                    let to = from + d;
                    if on_board(to)
                        && (self.piece(to) * me < 0 || self.passed == u8::try_from(to).ok())
                    {
                        pawn(to, true);
                    }
                }
                if self.piece(from + up) == 0 {
                    pawn(from + up, false);
                    let first = if me > 0 { 1 } else { 6 };
                    if from >> 4 == first && self.piece(from + 2 * up) == 0 {
                        pawn(from + 2 * up, false);
                    }
                }
                continue;
            }
            let ways: &[i32] = match p {
                N => &KNIGHT,
                R => &KING[..4],
                B => &KING[4..],
                _ => &KING,
            };
            for d in ways {
                let mut to = from + d;
                while on_board(to) {
                    let there = self.piece(to) * me;
                    if there > 0 {
                        break;
                    }
                    if there < 0 || !only_takes {
                        add(from, to, 0);
                    }
                    if there < 0 || p == N || p == K {
                        break;
                    }
                    to += d;
                }
            }
            if p == K && !only_takes {
                let (short, long) = if me > 0 { (1, 2) } else { (4, 8) };
                let free = |a: i32| self.piece(from + a) == 0;
                let safe = |a: i32| !self.attacked((from + a) as u8, -me);
                if self.castle & short != 0 && free(1) && free(2) && safe(0) && safe(1) && safe(2) {
                    add(from, from + 2, 0);
                }
                if self.castle & long != 0
                    && free(-1)
                    && free(-2)
                    && free(-3)
                    && safe(0)
                    && safe(-1)
                    && safe(-2)
                {
                    add(from, from - 2, 0);
                }
            }
        }
    }

    /// The position after a move. `None` if the own king could then be taken.
    fn after(&self, m: Move) -> Option<Self> {
        let mut b = self.clone();
        let me = self.side();
        let (from, to) = (usize::from(m.from), usize::from(m.to));
        let p = b.at[from];
        let takes = b.at[to] != 0;
        b.at[from] = 0;
        b.at[to] = if m.new == 0 { p } else { m.new * me };
        b.passed = None;
        b.quiet += 1;
        if p.abs() == P {
            b.quiet = 0;
            if self.passed == Some(m.to) && m.from & 7 != m.to & 7 {
                b.at[(i32::from(m.to) - 16 * i32::from(me)) as usize] = 0;
            }
            if m.from.abs_diff(m.to) == 32 {
                b.passed = Some((m.from + m.to) / 2);
            }
        }
        if takes {
            b.quiet = 0;
        }
        if p.abs() == K {
            b.kings[usize::from(me < 0)] = m.to;
            if m.from.abs_diff(m.to) == 2 {
                let (rook, new) = if m.to > m.from {
                    (to + 1, to - 1)
                } else {
                    (to - 2, to + 1)
                };
                b.at[new] = b.at[rook];
                b.at[rook] = 0;
            }
        }
        // A king or rook that has moved, or a rook that was taken, ends castling.
        for (sq, bits) in [(4, 3), (7, 1), (0, 2), (116, 12), (119, 4), (112, 8)] {
            if m.from == sq || m.to == sq {
                b.castle &= !bits;
            }
        }
        if b.attacked(b.kings[usize::from(me < 0)], -me) {
            return None;
        }
        b.white = !self.white;
        b.number += u32::from(me < 0);
        Some(b)
    }

    pub fn moves(&self) -> Vec<Move> {
        let mut all = Vec::with_capacity(48);
        self.raw(false, &mut all);
        all.retain(|m| self.after(*m).is_some());
        all
    }

    /// What makes two positions the same for the rule of three repetitions.
    fn key(&self) -> u64 {
        // A small mixing function instead of a table of random numbers.
        let mut h = 0x9e37_79b9_7f4a_7c15u64;
        let mut mix = |v: u64| {
            h = (h ^ v).wrapping_mul(0xff51_afd7_ed55_8ccd);
            h ^= h >> 32;
        };
        for row in 0..8 {
            let mut v = 0u64;
            for x in 0..8 {
                v = v << 8 | u64::from(self.at[row * 16 + x] as u8);
            }
            mix(v);
        }
        mix(u64::from(self.castle) << 1 | u64::from(self.white));
        // Only counts if a pawn could really take there.
        let me = i32::from(self.side());
        let real = self.passed.filter(|sq| {
            [15, 17].iter().any(|d| {
                let from = i32::from(*sq) - d * me;
                on_board(from) && self.piece(from) == P * self.side()
            })
        });
        mix(real.map_or(200, u64::from));
        h
    }

    /// Neither side has enough left to win.
    fn too_little(&self) -> bool {
        let (mut knights, mut colors) = (0, [false; 2]);
        for (sq, p) in self.at.iter().enumerate().filter(|(_, p)| **p != 0) {
            match p.abs() {
                K => {}
                N => knights += 1,
                B => colors[(sq + (sq >> 4)) & 1] = true,
                _ => return false,
            }
        }
        match knights {
            // Any number of bishops, as long as all stand on one color.
            0 => !(colors[0] && colors[1]),
            1 => colors == [false; 2],
            _ => false,
        }
    }

    /// A move as people write it, such as Nf3 or exd5.
    fn written(&self, m: Move, all: &[Move]) -> String {
        let p = self.at[usize::from(m.from)].abs();
        let takes = self.at[usize::from(m.to)] != 0 || (p == P && m.from & 7 != m.to & 7);
        let mut s = String::new();
        if p == K && m.from.abs_diff(m.to) == 2 {
            s += if m.to > m.from { "O-O" } else { "O-O-O" };
        } else {
            if p == P {
                if takes {
                    s.push(char::from(b'a' + (m.from & 7)));
                }
            } else {
                s.push(letter(p));
                // Another one of the same kind could go there too: say which.
                let twins: Vec<_> = all
                    .iter()
                    .filter(|o| {
                        o.to == m.to && o.from != m.from && self.at[usize::from(o.from)].abs() == p
                    })
                    .collect();
                if !twins.is_empty() {
                    let from = name(m.from);
                    if twins.iter().all(|o| o.from & 7 != m.from & 7) {
                        s += &from[..1];
                    } else if twins.iter().all(|o| o.from >> 4 != m.from >> 4) {
                        s += &from[1..];
                    } else {
                        s += &from;
                    }
                }
            }
            if takes {
                s.push('x');
            }
            s += &name(m.to);
            if m.new != 0 {
                s.push('=');
                s.push(letter(m.new));
            }
        }
        if let Some(b) = self.after(m)
            && b.check()
        {
            s.push(if b.moves().is_empty() { '#' } else { '+' });
        }
        s
    }
}

/// Follows moves such as "e2e4 e7e5" from the start. Also returns how often each position came.
fn follow(moves: &[&str]) -> Result<(Board, HashMap<u64, u32>, Vec<String>)> {
    let mut b = Board::read(START)?;
    let mut seen = HashMap::from([(b.key(), 1)]);
    let mut written = Vec::new();
    for t in moves {
        let all = b.moves();
        let m = *all
            .iter()
            .find(|m| m.text() == *t)
            .with_context(|| format!("{t} is not allowed here"))?;
        written.push(b.written(m, &all));
        b = b.after(m).context("the king would be in check")?;
        *seen.entry(b.key()).or_insert(0) += 1;
    }
    Ok((b, seen, written))
}

fn look(moves: &[&str]) -> Result<Value> {
    let (b, seen, written) = follow(moves)?;
    let all = b.moves();
    let end = if all.is_empty() {
        if b.check() { "mate" } else { "stalemate" }
    } else if b.too_little() {
        "too little"
    } else if seen.get(&b.key()).is_some_and(|n| *n >= 3) {
        "repeated"
    } else if b.quiet >= 100 {
        "fifty"
    } else {
        ""
    };
    let board: String = (0..64)
        .map(|i| letter(b.at[(7 - i / 8) * 16 + i % 8]))
        .collect();
    Ok(json!({
        "board": board, "white": b.white, "check": b.check(), "end": end, "written": written,
        "moves": if end.is_empty() { all.iter().map(|m| m.text()).collect() } else { Vec::new() },
    }))
}

// ---- The computer player ----

const VALUE: [i32; 7] = [0, 100, 320, 330, 500, 950, 0];
/// How good a place is, seen from white's side, row 8 first. Middle game; the king has a
/// second table for when few pieces are left.
#[rustfmt::skip]
const PLACES: [[i8; 64]; 7] = [
    [ // pawn
      0,  0,  0,  0,  0,  0,  0,  0, 50, 50, 50, 50, 50, 50, 50, 50, 12, 14, 22, 32, 32, 22, 14, 12,  6,  6, 12, 26, 26, 12,  6,  6,
      0,  2,  8, 22, 22,  4,  2,  0,  4, -2, -4,  4,  4, -8, -2,  4,  4,  8,  8,-20,-20, 10,  8,  4,  0,  0,  0,  0,  0,  0,  0,  0],
    [ // knight
    -50,-38,-28,-28,-28,-28,-38,-50,-38,-18,  2,  2,  2,  2,-18,-38,-28,  4, 14, 18, 18, 14,  4,-28,-26,  6, 18, 22, 22, 18,  6,-26,
    -28,  2, 16, 20, 20, 16,  2,-28,-28,  6, 12, 14, 14, 12,  6,-28,-38,-18,  0,  6,  6,  0,-18,-38,-50,-34,-28,-26,-26,-28,-34,-50],
    [ // bishop
    -18,-10,-10,-10,-10,-10,-10,-18,-10,  4,  0,  0,  0,  0,  4,-10,-10,  0,  8, 10, 10,  8,  0,-10, -8,  8,  8, 12, 12,  8,  8, -8,
     -8,  2, 12, 14, 14, 12,  2, -8, -8, 10, 10, 10, 10, 10, 10, -8,-10, 12,  4,  4,  4,  4, 12,-10,-18,-10,-14,-10,-10,-14,-10,-18],
    [ // rook
      4,  4,  4,  6,  6,  4,  4,  4,  8, 14, 14, 14, 14, 14, 14,  8, -4,  0,  0,  2,  2,  0,  0, -4, -4,  0,  0,  2,  2,  0,  0, -4,
     -4,  0,  0,  2,  2,  0,  0, -4, -4,  0,  0,  2,  2,  0,  0, -4, -6,  0,  2,  4,  4,  2,  0, -6, -4, -2,  6, 12, 12,  8, -2, -4],
    [ // queen
    -18,-10, -8, -4, -4, -8,-10,-18, -8,  0,  2,  2,  2,  2,  0, -8, -8,  2,  6,  6,  6,  6,  2, -8, -4,  2,  6,  8,  8,  6,  2, -4,
     -2,  2,  6,  8,  8,  6,  2, -4, -8,  4,  6,  4,  4,  6,  2, -8,-10,  0,  4,  2,  2,  0,  0,-10,-18,-10, -8, -2, -6, -8,-10,-18],
    [ // king, middle game
    -40,-45,-45,-55,-55,-45,-45,-40,-40,-45,-45,-55,-55,-45,-45,-40,-35,-40,-40,-50,-50,-40,-40,-35,-30,-35,-38,-45,-45,-38,-35,-30,
    -24,-28,-32,-38,-38,-32,-28,-24,-14,-20,-22,-26,-26,-22,-20,-14,  8,  6, -8,-14,-14, -8,  6,  8, 16, 28, 10, -6,  0,  8, 32, 18],
    [ // king, at the end
    -45,-32,-24,-18,-18,-24,-32,-45,-26,-12,  2,  6,  6,  2,-12,-26,-24,  0, 20, 28, 28, 20,  0,-24,-24,  0, 26, 36, 36, 26,  0,-24,
    -24, -2, 24, 34, 34, 24, -2,-24,-26, -4, 14, 22, 22, 14, -4,-26,-32,-14,  2,  6,  6,  2,-14,-32,-48,-34,-26,-22,-22,-26,-34,-48],
];

impl Board {
    /// How good the position is for the side to move, in hundredths of a pawn.
    fn rate(&self) -> i32 {
        let (mut sum, mut left) = (0, 0);
        let mut pawns = [[0i32; 8]; 2];
        let mut bishops = [0; 2];
        for row in 0..8usize {
            for x in 0..8usize {
                let p = self.at[row * 16 + x];
                if p == 0 {
                    continue;
                }
                let (kind, black) = (usize::from(p.unsigned_abs()), p < 0);
                if p.abs() != K {
                    let place = if black {
                        row * 8 + x
                    } else {
                        (7 - row) * 8 + x
                    };
                    let v = VALUE[kind] + i32::from(PLACES[kind - 1][place]);
                    sum += if black { -v } else { v };
                    if p.abs() == P {
                        pawns[usize::from(black)][x] += 1;
                    } else {
                        left += VALUE[kind];
                    }
                    if p.abs() == B {
                        bishops[usize::from(black)] += 1;
                    }
                }
            }
        }
        // 256 with all pieces on the board, 0 with none.
        let full = (left * 256 / 6400).min(256);
        for (i, sq) in self.kings.iter().enumerate() {
            let (row, x) = (usize::from(sq >> 4), usize::from(sq & 7));
            let place = if i == 1 {
                row * 8 + x
            } else {
                (7 - row) * 8 + x
            };
            let v = (i32::from(PLACES[5][place]) * full
                + i32::from(PLACES[6][place]) * (256 - full))
                / 256;
            sum += if i == 1 { -v } else { v };
        }
        for i in 0..2 {
            let mut v = if bishops[i] > 1 { 30 } else { 0 };
            for x in 0..8 {
                if pawns[i][x] == 0 {
                    continue;
                }
                v -= 14 * (pawns[i][x] - 1);
                let beside = |f: &[i32; 8]| {
                    x.checked_sub(1).map_or(0, |l| f[l]) + f.get(x + 1).copied().unwrap_or(0)
                };
                if beside(&pawns[i]) == 0 {
                    v -= 12;
                }
                // Nothing of the other side is in the way.
                if pawns[1 - i][x] + beside(&pawns[1 - i]) == 0 {
                    v += 22 + (256 - full) / 10;
                }
            }
            sum += if i == 1 { -v } else { v };
        }
        // With a big lead near the end, drive the other king to the edge.
        if full < 80 && sum.abs() > 300 {
            let lose = usize::from(sum > 0);
            let at = |i: usize| (i32::from(self.kings[i] >> 4), i32::from(self.kings[i] & 7));
            let ((ly, lx), (wy, wx)) = (at(lose), at(1 - lose));
            let edge = (2 * ly - 7).abs() + (2 * lx - 7).abs();
            let near = 14 - (ly - wy).abs() - (lx - wx).abs();
            sum += sum.signum() * (edge * 4 + near * 4);
        }
        10 + if self.white { sum } else { -sum }
    }
}

/// What was found out about a position before.
#[derive(Clone, Copy)]
struct Known {
    key: u64,
    depth: i8,
    /// 0 exact, 1 at least, 2 at most.
    kind: u8,
    score: i32,
    best: Option<Move>,
}

struct Search {
    known: Vec<Option<Known>>,
    /// Quiet moves that were good at the same depth elsewhere.
    killers: Vec<[Option<Move>; 2]>,
    history: Vec<i32>,
    path: Vec<u64>,
    seen: HashMap<u64, u32>,
    end: Instant,
    count: u64,
    stop: bool,
}

impl Search {
    fn new(seen: HashMap<u64, u32>, time: Duration) -> Self {
        Self {
            // About 10 MB, so that it also runs on small PCs.
            known: vec![None; 1 << 18],
            killers: vec![[None; 2]; 128],
            history: vec![0; 128 * 128],
            path: Vec::new(),
            seen,
            end: Instant::now() + time,
            count: 0,
            stop: false,
        }
    }

    /// Sorts moves so that the likely best comes first: that is what makes searching fast.
    fn order(&self, b: &Board, moves: &mut [Move], first: Option<Move>, ply: usize) {
        moves.sort_by_cached_key(|m| {
            if Some(*m) == first {
                return i32::MIN;
            }
            let victim = usize::from(b.at[usize::from(m.to)].unsigned_abs());
            let by = usize::from(b.at[usize::from(m.from)].unsigned_abs());
            let score = if victim > 0 || m.new == Q {
                1_000_000 + VALUE[victim] * 16 - VALUE[by] + i32::from(m.new) * 100
            } else if self.killers[ply.min(127)].contains(&Some(*m)) {
                900_000
            } else {
                self.history[usize::from(m.from) * 128 + usize::from(m.to)]
            };
            -score
        });
    }

    /// Follows only captures, so that the count is not made in the middle of an exchange.
    fn calm(&mut self, b: &Board, mut low: i32, high: i32, ply: usize) -> i32 {
        self.count += 1;
        let now = b.rate();
        if now >= high || ply > 100 {
            return now;
        }
        low = low.max(now);
        let mut moves = Vec::with_capacity(16);
        b.raw(true, &mut moves);
        self.order(b, &mut moves, None, 127);
        for m in moves {
            let gain = VALUE[usize::from(b.at[usize::from(m.to)].unsigned_abs())];
            if now + gain + 200 < low && m.new == 0 {
                continue;
            }
            let Some(next) = b.after(m) else { continue };
            let s = -self.calm(&next, -high, -low, ply + 1);
            if s >= high {
                return s;
            }
            low = low.max(s);
        }
        low
    }

    fn go(
        &mut self,
        b: &Board,
        depth: i32,
        mut low: i32,
        high: i32,
        ply: usize,
        skip: bool,
    ) -> i32 {
        if self.count & 1023 == 0 && Instant::now() > self.end {
            self.stop = true;
        }
        if self.stop {
            return 0;
        }
        let key = b.key();
        if ply > 0
            && (b.quiet >= 100
                || self.path.contains(&key)
                || self.seen.get(&key).is_some_and(|n| *n >= 2)
                || b.too_little())
        {
            return 0;
        }
        let check = b.check();
        let depth = depth + i32::from(check);
        if depth <= 0 {
            return self.calm(b, low, high, ply);
        }
        self.count += 1;
        let slot = key as usize & (self.known.len() - 1);
        let mut first = None;
        if let Some(k) = self.known[slot].filter(|k| k.key == key) {
            first = k.best;
            // Mates are counted from here, not from where they were found.
            let s = match k.score {
                s if s > MATE - 500 => s - ply as i32,
                s if s < 500 - MATE => s + ply as i32,
                s => s,
            };
            if ply > 0
                && i32::from(k.depth) >= depth
                && (k.kind == 0 || (k.kind == 1 && s >= high) || (k.kind == 2 && s <= low))
            {
                return s;
            }
        }
        // If even doing nothing is good enough, a real move is too. Not near the end, where
        // having to move can be bad.
        let pieces =
            b.at.iter()
                .filter(|p| **p * b.side() > P && p.abs() != K)
                .count();
        if skip && !check && depth >= 3 && pieces > 0 && high < MATE - 500 && b.rate() >= high {
            let mut other = b.clone();
            other.white = !b.white;
            other.passed = None;
            self.path.push(key);
            let s = -self.go(&other, depth - 3, -high, -high + 1, ply + 1, false);
            self.path.pop();
            if s >= high && !self.stop {
                return high;
            }
        }
        let mut moves = Vec::with_capacity(48);
        b.raw(false, &mut moves);
        self.order(b, &mut moves, first, ply);
        let start = low;
        let (mut best, mut best_move, mut tried) = (-MATE, None, 0);
        self.path.push(key);
        for m in moves {
            let Some(next) = b.after(m) else { continue };
            tried += 1;
            let quiet = b.at[usize::from(m.to)] == 0 && m.new == 0;
            let mut s;
            if tried == 1 {
                s = -self.go(&next, depth - 1, -high, -low, ply + 1, true);
            } else {
                // Later moves are only asked if they are better at all, quiet ones less deep.
                let less = i32::from(quiet && !check && depth >= 3 && tried > 4);
                s = -self.go(&next, depth - 1 - less, -low - 1, -low, ply + 1, true);
                if s > low && (less > 0 || s < high) {
                    s = -self.go(&next, depth - 1, -high, -low, ply + 1, true);
                }
            }
            if self.stop {
                break;
            }
            if s > best {
                (best, best_move) = (s, Some(m));
            }
            low = low.max(s);
            if low >= high {
                if quiet {
                    let k = &mut self.killers[ply.min(127)];
                    if k[0] != Some(m) {
                        *k = [Some(m), k[0]];
                    }
                    let h = &mut self.history[usize::from(m.from) * 128 + usize::from(m.to)];
                    *h = (*h + depth * depth).min(800_000);
                }
                break;
            }
        }
        self.path.pop();
        if self.stop {
            return 0;
        }
        if tried == 0 {
            return if check { ply as i32 - MATE } else { 0 };
        }
        let kind = if best >= high {
            1
        } else if best <= start {
            2
        } else {
            0
        };
        let score = match best {
            s if s > MATE - 500 => s + ply as i32,
            s if s < 500 - MATE => s - ply as i32,
            s => s,
        };
        self.known[slot] = Some(Known {
            key,
            depth: depth.min(100) as i8,
            kind,
            score,
            best: best_move,
        });
        best
    }
}

impl Search {
    /// Looks one move further each time, until the time is up. Returns the best move, how good it
    /// is for the side to move, and how many moves ahead that was seen.
    fn deeper(&mut self, b: &Board, deepest: i32) -> (Option<Move>, i32, i32) {
        let begin = Instant::now();
        let mut all = b.moves();
        self.order(b, &mut all, None, 0);
        let mut found = (all.first().copied(), b.rate(), 0);
        for depth in 1..=deepest {
            let score = self.go(b, depth, -MATE, MATE, 0, false);
            if self.stop {
                break;
            }
            let slot = b.key() as usize & (self.known.len() - 1);
            let best = self.known[slot]
                .filter(|k| k.key == b.key())
                .and_then(|k| k.best);
            found = (best.or(found.0), score, depth);
            // Nothing better than a mate can be found, and with less than half the time left the
            // next step would not be finished.
            let now = Instant::now();
            if score.abs() > MATE - 500 || now - begin > self.end.saturating_duration_since(now) {
                break;
            }
        }
        found
    }
}

/// Who is better, always seen from white's side.
fn rate(moves: &[&str]) -> Result<Value> {
    let (b, seen, _) = follow(moves)?;
    let mut s = Search::new(seen, Duration::from_millis(900));
    let (best, score, depth) = s.deeper(&b, 40);
    let side = if b.white { 1 } else { -1 };
    // Half moves until mate, as full moves.
    let mate =
        (score.abs() > MATE - 500).then(|| side * score.signum() * (MATE - score.abs() + 1) / 2);
    Ok(json!({
        "after": moves.len(), "score": side * score, "mate": mate, "depth": depth,
        "best": best.map(Move::text),
    }))
}

/// Small steps of chance, so that games differ.
struct Dice(u64);

impl Dice {
    fn new() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self(t.map_or(1, |t| t.as_nanos() as u64) | 1)
    }
    fn up_to(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as i32
    }
}

/// The computer's move. Level 1 looks two moves ahead and errs often, 2 looks four ahead and
/// errs a little, 3 plays as well as it can in two seconds.
fn choose(b: &Board, seen: HashMap<u64, u32>, level: u32, dice: &mut Dice) -> Option<Move> {
    let (deepest, time, error) = match level {
        1 => (2, 1000, 130),
        2 => (4, 1500, 25),
        _ => (40, 2000, if b.number <= 4 { 24 } else { 0 }),
    };
    let mut s = Search::new(seen, Duration::from_millis(time));
    let all = b.moves();
    if all.len() < 2 || error > 0 {
        // Every move gets its own exact count, then a bit of chance.
        let depth = if level >= 3 { 4 } else { deepest };
        let mut rated: Vec<(i32, Move)> = Vec::new();
        for m in all {
            let next = b.after(m)?;
            let v = -s.go(&next, depth - 1, -MATE, MATE, 1, true);
            if s.stop && !rated.is_empty() {
                break;
            }
            // A mate is always seen, on every level but the first.
            let luck = if v.abs() > MATE - 500 && level > 1 {
                0
            } else {
                dice.up_to(error) + dice.up_to(error)
            };
            rated.push((v + luck, m));
        }
        return rated.into_iter().max_by_key(|r| r.0).map(|r| r.1);
    }
    s.deeper(b, deepest).0
}

fn answer(line: &str, dice: &mut Dice) -> Result<Value> {
    let words: Vec<&str> = line.split_whitespace().collect();
    match words.split_first() {
        Some((&"look", moves)) => look(moves),
        Some((&"rate", moves)) => rate(moves),
        Some((&"think", rest)) => {
            let (level, moves) = rest.split_first().context("which level?")?;
            let (b, seen, _) = follow(moves)?;
            let m = choose(&b, seen, level.parse()?, dice).context("there is no move")?;
            Ok(json!({"plays": m.text()}))
        }
        _ => anyhow::bail!("expected look, think or rate"),
    }
}

pub fn host() -> Result<()> {
    let mut dice = Dice::new();
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let reply =
            answer(&line?, &mut dice).unwrap_or_else(|e| json!({"error": format!("{e:#}")}));
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(b: &Board, depth: u32) -> u64 {
        let mut all = Vec::new();
        b.raw(false, &mut all);
        all.into_iter()
            .filter_map(|m| b.after(m))
            .map(|n| if depth == 1 { 1 } else { count(&n, depth - 1) })
            .sum()
    }

    /// Known numbers of possible games, which only come out right if every rule is.
    #[test]
    fn every_rule() -> Result<()> {
        for (fen, depth, want) in [
            (START, 4, 197_281),
            (
                "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                3,
                97_862,
            ),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4, 43_238),
            (
                "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
                3,
                9_467,
            ),
            (
                "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
                3,
                62_379,
            ),
        ] {
            assert_eq!(count(&Board::read(fen)?, depth), want, "{fen}");
        }
        Ok(())
    }

    #[test]
    fn games_end_as_they_should() -> Result<()> {
        let end = |t: &str| -> Result<Value> { look(&t.split_whitespace().collect::<Vec<_>>()) };
        let fools = end("f2f3 e7e5 g2g4 d8h4")?;
        assert_eq!(fools["end"], "mate");
        assert_eq!(fools["written"], json!(["f3", "e5", "g4", "Qh4#"]));
        let back = "g1f3 g8f6 f3g1 f6g8 ";
        assert_eq!(end(back)?["end"], "");
        assert_eq!(end(&back.repeat(2))?["end"], "repeated");
        assert!(end("e2e5").is_err());
        for (fen, little) in [
            ("8/8/4k3/8/8/4K3/8/8 w - - 0 1", true),
            ("8/8/4k3/8/8/4KN2/8/8 w - - 0 1", true),
            ("8/8/4kb2/8/8/4KB2/8/8 w - - 0 1", false),
            ("8/8/4k3/8/8/4K2P/8/8 w - - 0 1", false),
            ("8/8/4kn2/8/8/4KN2/8/8 w - - 0 1", false),
        ] {
            assert_eq!(Board::read(fen)?.too_little(), little, "{fen}");
        }
        Ok(())
    }

    #[test]
    fn finds_mates_and_free_pieces() -> Result<()> {
        let mut dice = Dice(7);
        for (fen, want) in [
            ("6k1/5ppp/8/8/8/8/8/R3K3 w Q - 0 1", "a1a8"),
            (
                "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
                "h5f7",
            ),
            ("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1", "e4d5"),
        ] {
            let b = Board::read(fen)?;
            for level in [2, 3] {
                let m = choose(&b, HashMap::new(), level, &mut dice).context("no move")?;
                assert_eq!(m.text(), want, "{fen} on level {level}");
            }
        }
        Ok(())
    }

    #[test]
    fn rates_from_whites_side() -> Result<()> {
        let of = |t: &str| rate(&t.split_whitespace().collect::<Vec<_>>());
        // Black can mate at once, then white has lost the queen for nothing.
        let mate = of("f2f3 e7e5 g2g4")?;
        assert_eq!((&mate["mate"], &mate["best"]), (&json!(-1), &json!("d8h4")));
        let queen = of("e2e4 e7e5 d1h5 b8c6 h5f7 e8f7")?;
        assert!(queen["score"].as_i64().is_some_and(|n| n < -500), "{queen}");
        Ok(())
    }

    /// Whole games: the stronger level must win. Slow, so only on request.
    #[test]
    #[ignore = "takes minutes"]
    fn levels_differ() -> Result<()> {
        let mut dice = Dice::new();
        for (weak, strong) in [(1, 2), (2, 3)] {
            let mut points = [0.0, 0.0];
            for game in 0..6 {
                let mut moves: Vec<String> = Vec::new();
                loop {
                    let list: Vec<&str> = moves.iter().map(String::as_str).collect();
                    let now = look(&list)?;
                    if now["end"] != "" || moves.len() > 240 {
                        let strong_lost = moves.len() % 2 == game % 2;
                        if now["end"] != "mate" {
                            points = [points[0] + 0.5, points[1] + 0.5];
                        } else {
                            points[usize::from(!strong_lost)] += 1.0;
                        }
                        break;
                    }
                    let strong_moves = moves.len() % 2 == game % 2;
                    let (b, seen, _) = follow(&list)?;
                    let level = if strong_moves { strong } else { weak };
                    let m = choose(&b, seen, level, &mut dice).context("no move")?;
                    moves.push(m.text());
                }
            }
            println!("level {weak} against {strong}: {points:?}");
            assert!(points[1] > points[0]);
        }
        Ok(())
    }
}
