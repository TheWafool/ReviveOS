//! The moving logo while the PC starts. A separate process draws it, so it costs no time
//! and can never hold up the start.

use crate::logo::{self, Look, TOOTH};
use crate::screen::{self, Color, Grid, Kind};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::time::{Duration, Instant};

const TTY: &str = "/dev/tty1";
const NAME: &str = "revive-splash";
const PID: &str = "/run/revive-splash";
const FRAME: Duration = Duration::from_millis(60);
/// Frames until every part of the logo is there.
const DONE: usize = 32;
const PER_TOOTH: usize = 10;

/// Starts the animation. Call this only while the program has one thread.
pub fn start(text: &str) {
    if !screen::has_screen() || crate::sys::cmdline().iter().any(|w| w == "revive.nosplash") {
        return;
    }
    // SAFETY: there is only one thread, so the child is a complete copy.
    match unsafe { libc::fork() } {
        0 => {
            // SAFETY: the name is a valid C string, at most 15 characters long.
            unsafe { libc::prctl(libc::PR_SET_NAME, c"revive-splash".as_ptr()) };
            let _ = play(text);
            std::process::exit(0);
        }
        pid if pid > 0 => {
            let _ = fs::write(PID, pid.to_string());
        }
        _ => {}
    }
}

/// Ends the animation and gives the screen back. `wait`: let the logo finish appearing.
pub fn stop(wait: bool) {
    let Some(pid) = fs::read_to_string(PID)
        .ok()
        .and_then(|p| p.trim().parse::<i32>().ok())
    else {
        return;
    };
    let _ = fs::remove_file(PID);
    let alive = || fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|n| n.trim() == NAME);
    if alive() {
        if wait && let Ok(age) = fs::metadata(format!("/proc/{pid}")).and_then(|m| m.modified()) {
            let whole = FRAME * (DONE as u32 + 4);
            let age = age.elapsed().unwrap_or(whole);
            std::thread::sleep(whole.saturating_sub(age));
        }
        // SAFETY: plain system calls; the name above says it is our own process.
        unsafe { libc::kill(pid, libc::SIGTERM) };
        let begin = Instant::now();
        while alive() && begin.elapsed() < Duration::from_secs(1) {
            // SAFETY: collects the child if it is ours, otherwise does nothing.
            unsafe { libc::waitpid(pid, std::ptr::null_mut(), libc::WNOHANG) };
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    if let Ok(mut t) = OpenOptions::new().write(true).open(TTY) {
        let _ = t.write_all(&screen::normal());
    }
}

fn play(text: &str) -> std::io::Result<()> {
    let mut tty = OpenOptions::new().read(true).write(true).open(TTY)?;
    let fd = tty.as_raw_fd();
    let begin = Instant::now();
    let mut grid: Option<Grid> = None;
    let mut turns: Vec<Option<(usize, Vec<Color>)>> = vec![None; PER_TOOTH];
    let share = |n: usize, from: usize, to: usize| {
        ((n as f32 - from as f32) / (to - from) as f32).clamp(0.0, 1.0)
    };
    for n in 0usize.. {
        // The size changes when the graphics driver takes over the screen.
        let size = screen::size(fd).unwrap_or((80, 25));
        if grid.as_ref().is_none_or(|g| (g.cols, g.rows) != size) {
            // The colors first: the edges beside the text are only painted with the font.
            tty.write_all(&screen::colors())?;
            screen::readable_font(fd);
            tty.write_all(b"\x1b[?25l")?;
            let (cols, rows) = screen::size(fd).unwrap_or(size);
            grid = Some(Grid::new(cols, rows, Kind::Console));
            turns.fill(None);
        }
        let Some(g) = &mut grid else { continue };
        let high = [44, 36, 28, 20]
            .into_iter()
            .find(|h| logo::width(*h) + 4 <= g.cols && h / 2 + 8 <= g.rows)
            .unwrap_or(16);
        let look = Look {
            beat: share(n, 0, 14),
            letter: share(n, 10, 22),
            gear: share(n, 20, 28),
            turn: n.saturating_sub(20) as f32 % PER_TOOTH as f32 / PER_TOOTH as f32 * TOOTH,
        };
        let drawing = if n < DONE {
            &logo::draw(high, look, Color::Back)
        } else {
            // From here on it repeats, so each picture is drawn only once.
            turns[(n - 20) % PER_TOOTH].get_or_insert_with(|| logo::draw(high, look, Color::Back))
        };
        g.clear();
        let top = (g.rows.saturating_sub(high / 2 + 4)) / 2;
        let left = g.cols.saturating_sub(drawing.0) / 2;
        logo::put(g, left, top, drawing);
        let text = if begin.elapsed() > Duration::from_secs(20) {
            "This is taking longer than usual"
        } else {
            text
        };
        let at = g.cols.saturating_sub(text.chars().count()) / 2;
        g.text(at, top + high / 2 + 3, text, Color::Grey);
        // Now and then everything, in case something else wrote on the screen.
        if n % 32 == 31 {
            g.forget();
        }
        let mut bytes = g.changes();
        if bytes.starts_with(b"\x1b[0m\x1b[2J") && n > 0 {
            bytes.drain(..8);
        }
        tty.write_all(&bytes)?;
        if begin.elapsed() > Duration::from_secs(360) {
            break;
        }
        std::thread::sleep((FRAME * (n as u32 + 1)).saturating_sub(begin.elapsed()));
    }
    Ok(())
}
