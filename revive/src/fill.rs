//! `revive paint-fill IN OUT X Y RED GREEN BLUE`: fills an area of one color for Paint. OUT gets
//! only the pixels that change, and the answer says where they belong.

use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::fs::File;
use std::io::{BufReader, BufWriter};

/// How different a pixel of the same area may be, for pictures from cameras.
const NEAR: u8 = 48;

struct Picture {
    w: usize,
    h: usize,
    dots: Vec<[u8; 4]>,
}

#[derive(Debug, PartialEq)]
struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

fn far(a: [u8; 4], b: [u8; 4]) -> u32 {
    (0..3).map(|i| u32::from(a[i].abs_diff(b[i]))).sum()
}

/// The pixels to change (the rest is clear), as large as the picture, and where they are.
fn fill(p: &Picture, x: usize, y: usize, to: [u8; 3]) -> (Vec<[u8; 4]>, Area) {
    let old = p.dots[y * p.w + x];
    let same = |i: usize| (0..4).all(|c| p.dots[i][c].abs_diff(old[c]) <= NEAR);
    let mut inside = vec![false; p.dots.len()];
    let mut out = vec![[0; 4]; p.dots.len()];
    let (mut x0, mut x1, mut y0, mut y1) = (x, x, y, y);
    let mut todo = vec![(x, y)];
    while let Some((px, py)) = todo.pop() {
        let row = py * p.w;
        if inside[row + px] {
            continue;
        }
        let (mut l, mut r) = (px, px);
        while l > 0 && same(row + l - 1) {
            l -= 1;
        }
        while r + 1 < p.w && same(row + r + 1) {
            r += 1;
        }
        inside[row + l..=row + r].fill(true);
        out[row + l..=row + r].fill([to[0], to[1], to[2], 255]);
        (x0, x1, y0, y1) = (x0.min(l), x1.max(r), y0.min(py), y1.max(py));
        for ny in [py.checked_sub(1), Some(py + 1).filter(|n| *n < p.h)] {
            let Some(ny) = ny else { continue };
            // One start for each piece of the next row is enough.
            let mut open = false;
            for i in l..=r {
                let at = ny * p.w + i;
                let new = !inside[at] && same(at);
                if new && !open {
                    todo.push((i, ny));
                }
                open = new;
            }
        }
    }
    // The soft edge of a line around the area is a mix of the line and the old color. Its share
    // of the old color becomes the new one, so no pale ring stays.
    for py in y0..=y1 {
        for px in x0..=x1 {
            if !inside[py * p.w + px] {
                continue;
            }
            for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let step = |n: isize| {
                    let nx = px.checked_add_signed(dx * n).filter(|v| *v < p.w)?;
                    let ny = py.checked_add_signed(dy * n).filter(|v| *v < p.h)?;
                    Some(ny * p.w + nx)
                };
                // The line's own color is one step further.
                let (Some(edge), Some(line)) = (step(1), step(2)) else {
                    continue;
                };
                if inside[edge] || out[edge][3] > 0 {
                    continue;
                }
                let (here, full) = (far(p.dots[edge], old), far(p.dots[line], old));
                if full <= here {
                    continue;
                }
                let share = 1.0 - f64::from(here) / f64::from(full);
                let mut new = p.dots[edge];
                for c in 0..3 {
                    let v = f64::from(new[c]) + (f64::from(to[c]) - f64::from(old[c])) * share;
                    new[c] = v.clamp(0.0, 255.0) as u8;
                }
                out[edge] = new;
            }
        }
    }
    let (x0, y0) = (x0.saturating_sub(1), y0.saturating_sub(1));
    let (x1, y1) = ((x1 + 1).min(p.w - 1), (y1 + 1).min(p.h - 1));
    let area = Area {
        x: x0,
        y: y0,
        w: x1 - x0 + 1,
        h: y1 - y0 + 1,
    };
    (out, area)
}

fn read(path: &str) -> Result<Picture> {
    let mut d = png::Decoder::new(BufReader::new(File::open(path).context("no picture")?));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info()?;
    let mut b = vec![0; r.output_buffer_size().context("the picture is too large")?];
    let info = r.next_frame(&mut b)?;
    let b = &b[..info.buffer_size()];
    let dots = match info.color_type {
        png::ColorType::Rgba => b.as_chunks::<4>().0.to_vec(),
        png::ColorType::Rgb => b
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        png::ColorType::Grayscale => b.iter().map(|v| [*v, *v, *v, 255]).collect(),
        png::ColorType::GrayscaleAlpha => b
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| [c[0], c[0], c[0], c[1]])
            .collect(),
        png::ColorType::Indexed => bail!("unknown kind of picture"),
    };
    Ok(Picture {
        w: info.width as usize,
        h: info.height as usize,
        dots,
    })
}

pub fn command(args: &[String]) -> Result<()> {
    let [from, to, numbers @ ..] = args else {
        bail!("which picture?")
    };
    let n: Vec<usize> = numbers
        .iter()
        .map(|t| t.parse().context("not a number"))
        .collect::<Result<_>>()?;
    let [x, y, r, g, b] = n[..] else {
        bail!("where, and with which color?")
    };
    let p = read(from)?;
    ensure!(x < p.w && y < p.h, "outside the picture");
    let color = [r, g, b].map(|v| v.min(255) as u8);
    let (out, a) = fill(&p, x, y, color);
    let mut e = png::Encoder::new(
        BufWriter::new(File::create(to).context("writing the filled area")?),
        a.w as u32,
        a.h as u32,
    );
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fastest);
    let data: Vec<u8> = (a.y..a.y + a.h)
        .flat_map(|y| &out[y * p.w + a.x..y * p.w + a.x + a.w])
        .flatten()
        .copied()
        .collect();
    let mut w = e.write_header()?;
    w.write_image_data(&data)?;
    w.finish()?;
    println!("{}", json!({"x": a.x, "y": a.y, "w": a.w, "h": a.h}));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: [u8; 4] = [255, 255, 255, 255];
    const B: [u8; 4] = [0, 0, 0, 255];

    /// Fills must reach exactly what a slow and simple search reaches.
    #[test]
    fn reaches_the_whole_area_and_no_more() {
        let mut seed = 7u64;
        let mut chance = |n: u64| {
            seed = seed * 48271 % 2147483647;
            seed % n
        };
        for _ in 0..300 {
            let (w, h) = (5 + chance(30) as usize, 5 + chance(30) as usize);
            let dots = (0..w * h)
                .map(|_| if chance(100) < 38 { B } else { W })
                .collect();
            let p = Picture { w, h, dots };
            let (x, y) = (chance(w as u64) as usize, chance(h as u64) as usize);
            let old = p.dots[y * w + x];
            let mut want = vec![false; w * h];
            let mut todo = vec![(x, y)];
            while let Some((x, y)) = todo.pop() {
                let i = y * w + x;
                if want[i] || p.dots[i] != old {
                    continue;
                }
                want[i] = true;
                todo.extend(
                    [
                        (x.wrapping_sub(1), y),
                        (x + 1, y),
                        (x, y.wrapping_sub(1)),
                        (x, y + 1),
                    ]
                    .into_iter()
                    .filter(|(x, y)| *x < w && *y < h),
                );
            }
            let (out, a) = fill(&p, x, y, [200, 30, 30]);
            for i in 0..w * h {
                assert_eq!(out[i] == [200, 30, 30, 255], want[i]);
                if want[i] {
                    assert!(
                        (a.x..a.x + a.w).contains(&(i % w)) && (a.y..a.y + a.h).contains(&(i / w))
                    );
                }
            }
        }
    }

    #[test]
    fn soft_edges_take_the_new_color() {
        let half = [128, 128, 128, 255];
        let p = Picture {
            w: 5,
            h: 1,
            dots: vec![W, W, half, B, B],
        };
        let (out, _) = fill(&p, 0, 0, [255, 0, 0]);
        // Half red, half line.
        assert!(out[2][0] > 120 && out[2][1] < 5, "{:?}", out[2]);
        assert_eq!(out[3][3], 0);
    }
}
