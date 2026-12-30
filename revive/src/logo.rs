//! The ReviveOS logo, drawn from shapes at any size: a heartbeat, a round R and a gear.

use crate::screen::{Color, Grid};
use std::f32::consts::PI;

/// Size of the drawing in its own units.
const WIDE: f32 = 116.0;
const HIGH: f32 = 44.0;
const BEAT: [(f32, f32); 16] = [
    (0.0, 25.0),
    (7.0, 25.0),
    (9.5, 19.0),
    (12.0, 25.0),
    (14.0, 25.0),
    (18.0, 3.0),
    (23.0, 41.0),
    (27.0, 25.0),
    (60.0, 25.0),
    (93.0, 25.0),
    (95.5, 8.0),
    (100.0, 38.0),
    (103.0, 25.0),
    (105.5, 20.0),
    (108.0, 25.0),
    (116.0, 25.0),
];
const GEAR: (f32, f32) = (78.0, 29.0);
const TEETH: f32 = 8.0;
/// How far the gear turns until it looks the same again.
pub const TOOTH: f32 = 2.0 * PI / TEETH;

/// How far each part has appeared, from 0 to 1, and how far the gear has turned.
#[derive(Clone, Copy)]
pub struct Look {
    pub beat: f32,
    pub letter: f32,
    pub gear: f32,
    pub turn: f32,
}

pub const WHOLE: Look = Look {
    beat: 1.0,
    letter: 1.0,
    gear: 1.0,
    turn: 0.0,
};

fn distance(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx * dx + dy * dy;
    let t = if long == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / long).clamp(0.0, 1.0)
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn near(p: (f32, f32), line: &[(f32, f32)], width: f32) -> bool {
    line.windows(2)
        .any(|w| distance(p, w[0], w[1]) <= width / 2.0)
}

/// The first part of a line.
fn part(line: &[(f32, f32)], share: f32) -> Vec<(f32, f32)> {
    let long = |w: &[(f32, f32)]| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
    let mut left = share * line.windows(2).map(long).sum::<f32>();
    let mut out = vec![line[0]];
    for w in line.windows(2) {
        let l = long(w);
        if left <= 0.0 {
            break;
        }
        let t = (left / l).min(1.0);
        out.push((
            w[0].0 + (w[1].0 - w[0].0) * t,
            w[0].1 + (w[1].1 - w[0].1) * t,
        ));
        left -= l;
    }
    out
}

fn mix(a: [f32; 3], b: [f32; 3], share: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * share)
}

fn rgb(c: Color) -> [f32; 3] {
    c.rgb().map(f32::from)
}

/// The logo as colors, `high` dots high, on a background color.
pub fn draw(high: usize, look: Look, back: Color) -> (usize, Vec<Color>) {
    let scale = HIGH / high as f32;
    let wide = (WIDE / scale).round() as usize;
    let beat = part(&BEAT, look.beat);
    let mut bowl = vec![(34.0, 8.0)];
    bowl.extend((0..19).map(|i| {
        let a = (i as f32 * 10.0 - 90.0) * PI / 180.0;
        (46.0 + 9.0 * a.cos(), 16.0 + 8.0 * a.sin())
    }));
    bowl.push((34.0, 24.0));
    let letter: [&[(f32, f32)]; 3] = [
        &[(34.0, 8.0), (34.0, 37.0)],
        &bowl,
        &[(43.0, 25.0), (55.0, 37.0)],
    ];
    let shine: [&[(f32, f32)]; 2] = [&[(31.5, 8.0), (31.5, 34.0)], &[(34.0, 5.5), (47.0, 5.5)]];
    let (blank, main) = (rgb(back), rgb(Color::Main));
    let main = mix(blank, main, look.letter);
    let light = mix(blank, rgb(Color::Light), look.letter);
    let gear = mix(blank, rgb(Color::Text), look.gear);
    let line = rgb(Color::Line);
    // Thin parts stay at least one dot wide, and small drawings get hard edges.
    let thin = 1.9f32.max(scale * 1.05);
    let point = |p: (f32, f32)| -> [f32; 3] {
        if look.gear > 0.0 {
            let (x, y) = (p.0 - GEAR.0, p.1 - GEAR.1);
            let r = x.hypot(y);
            let a = (y.atan2(x) - look.turn + TOOTH / 4.0).rem_euclid(TOOTH) / TOOTH;
            let edge = if a < 0.5 { 13.1 } else { 9.5 };
            if r <= edge {
                return if r <= 4.0 { blank } else { gear };
            }
            if r <= edge + 1.8 {
                return blank;
            }
        }
        if look.letter > 0.0 && p.0 < 64.0 && p.0 > 26.0 {
            if shine.iter().any(|l| near(p, l, thin)) {
                return light;
            }
            if letter.iter().any(|l| near(p, l, 12.0)) {
                return main;
            }
            if letter.iter().any(|l| near(p, l, 14.5)) {
                return blank;
            }
        }
        if look.beat > 0.0 && near(p, &beat, thin) {
            return line;
        }
        blank
    };
    let choices = [
        back,
        Color::Shade,
        Color::Line,
        Color::Main,
        Color::Light,
        Color::Text,
        Color::Grey,
    ];
    let mut out = Vec::with_capacity(wide * high);
    for y in 0..high {
        for x in 0..wide {
            let samples: [[f32; 3]; 16] = std::array::from_fn(|i| {
                let (sx, sy) = ((i % 4) as f32 * 0.25 + 0.125, (i / 4) as f32 * 0.25 + 0.125);
                point(((x as f32 + sx) * scale, (y as f32 + sy) * scale))
            });
            let color = samples
                .iter()
                .fold([0f32; 3], |s, c| [0, 1, 2].map(|k| s[k] + c[k] / 16.0));
            // Small drawings get harder edges.
            let small = high < 28;
            let shines = samples.iter().filter(|c| **c == light).count() > 7;
            let fits = |c: &&Color| {
                !small || **c == back || matches!(c, Color::Line | Color::Main | Color::Text)
            };
            let far = |c: &Color| -> f32 {
                let v = rgb(*c);
                (0..3).map(|k| (v[k] - color[k]).powi(2)).sum()
            };
            let best = choices
                .iter()
                .filter(fits)
                .min_by(|a, b| far(a).total_cmp(&far(b)))
                .copied()
                .unwrap_or(back);
            out.push(if small && shines { Color::Light } else { best });
        }
    }
    (wide, out)
}

/// Puts a drawing on the grid, two dots per character.
pub fn put(g: &mut Grid, x: usize, y: usize, (wide, dots): &(usize, Vec<Color>)) {
    for (row, pair) in dots.chunks(wide * 2).enumerate() {
        for col in 0..*wide {
            let top = pair[col];
            g.dots(
                x + col,
                y + row,
                top,
                pair.get(wide + col).copied().unwrap_or(top),
            );
        }
    }
}

/// How wide a drawing of this height is.
pub fn width(high: usize) -> usize {
    (WIDE * high as f32 / HIGH).round() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_all_parts() {
        let (wide, dots) = draw(44, WHOLE, Color::Back);
        assert_eq!((wide, dots.len()), (116, 116 * 44));
        let at = |x: usize, y: usize| dots[y * wide + x];
        assert_eq!(at(34, 20), Color::Main);
        assert_eq!(at(78, 29), Color::Back);
        assert_eq!(at(78, 36), Color::Text);
        assert_eq!(at(3, 25), Color::Line);
        let none = Look {
            beat: 0.0,
            letter: 0.0,
            gear: 0.0,
            turn: 0.0,
        };
        assert!(
            draw(44, none, Color::Back)
                .1
                .iter()
                .all(|c| *c == Color::Back)
        );
    }
}
