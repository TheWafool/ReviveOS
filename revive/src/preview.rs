//! Pictures of single windows for the taskbar. `grim` takes them, but wants the window's ID,
//! which only the window manager's own list has. This asks for that list, with the few messages
//! of the Wayland protocol that it takes.

use anyhow::{Context, Result, bail, ensure};
use std::collections::BTreeMap;
use std::env;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const LIST: &str = "ext_foreign_toplevel_list_v1";
// The numbers we give to the things we ask for.
const DISPLAY: u32 = 1;
const REGISTRY: u32 = 2;
const FIRST: u32 = 3;
const WINDOWS: u32 = 4;
const SECOND: u32 = 5;

#[derive(Default, Debug, PartialEq)]
struct Window {
    app: String,
    title: String,
    id: String,
}

fn text(s: &str) -> Vec<u8> {
    let mut b = (s.len() as u32 + 1).to_ne_bytes().to_vec();
    b.extend(s.as_bytes());
    // Ends with a zero and fills up to four bytes.
    b.resize(4 + (s.len() + 1).next_multiple_of(4), 0);
    b
}

fn number(b: &[u8], at: usize) -> Result<u32> {
    let four = b.get(at..at + 4).context("a message is too short")?;
    Ok(u32::from_ne_bytes([four[0], four[1], four[2], four[3]]))
}

fn string(b: &[u8], at: usize) -> Result<String> {
    let len = number(b, at)? as usize;
    let s = b
        .get(at + 4..(at + 4 + len).saturating_sub(1))
        .context("a message is too short")?;
    Ok(String::from_utf8_lossy(s).into_owned())
}

fn send(to: &mut impl Write, what: u32, call: u32, body: &[u8]) -> Result<()> {
    let mut b = what.to_ne_bytes().to_vec();
    b.extend(((8 + body.len() as u32) << 16 | call).to_ne_bytes());
    b.extend(body);
    Ok(to.write_all(&b)?)
}

/// Every open window, in the order they were opened.
fn windows(s: &mut (impl Read + Write)) -> Result<Vec<Window>> {
    send(s, DISPLAY, 1, &REGISTRY.to_ne_bytes())?;
    send(s, DISPLAY, 0, &FIRST.to_ne_bytes())?;
    let mut found: BTreeMap<u32, Window> = BTreeMap::new();
    let mut order = Vec::new();
    let mut list = None;
    loop {
        let mut head = [0; 8];
        s.read_exact(&mut head)?;
        let (who, size) = (number(&head, 0)?, number(&head, 4)?);
        let mut b = vec![0; (size as usize >> 16).saturating_sub(8)];
        s.read_exact(&mut b)?;
        match (who, size & 0xffff) {
            (DISPLAY, 0) => bail!("the window manager refused: {}", string(&b, 8)?),
            (REGISTRY, 0) if string(&b, 4)? == LIST => list = Some(number(&b, 0)?),
            (FIRST, 0) => {
                let name = list.context("the window manager has no list of windows")?;
                let mut bind = name.to_ne_bytes().to_vec();
                bind.extend(text(LIST));
                bind.extend(1u32.to_ne_bytes());
                bind.extend(WINDOWS.to_ne_bytes());
                send(s, REGISTRY, 0, &bind)?;
                send(s, DISPLAY, 0, &SECOND.to_ne_bytes())?;
            }
            (WINDOWS, 0) => {
                order.push(number(&b, 0)?);
                found.insert(number(&b, 0)?, Window::default());
            }
            (SECOND, 0) => break,
            (w, call @ 2..=4) => {
                if let Some(w) = found.get_mut(&w) {
                    let to = match call {
                        2 => &mut w.title,
                        3 => &mut w.app,
                        _ => &mut w.id,
                    };
                    *to = string(&b, 0)?;
                }
            }
            _ => {}
        }
    }
    Ok(order.iter().filter_map(|n| found.remove(n)).collect())
}

/// Writes a small picture of a window. `nth` counts windows with the same app and title.
pub fn take(app: &str, title: &str, nth: usize, out: &Path) -> Result<()> {
    let dir = env::var_os("XDG_RUNTIME_DIR").context("not in a desktop")?;
    let display = env::var_os("WAYLAND_DISPLAY").context("not in a desktop")?;
    let mut s = UnixStream::connect(Path::new(&dir).join(display))?;
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    let all = windows(&mut s)?;
    let w = all
        .iter()
        .filter(|w| w.app == app && w.title == title)
        .nth(nth)
        .context("this window is gone")?;
    let done = Command::new("grim")
        .args(["-s", "0.4", "-l", "1", "-T", &w.id])
        .arg(out)
        .status()
        .context("starting grim")?;
    ensure!(done.success(), "no picture of this window");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Plays back what a window manager says.
    struct Talk(Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Talk {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.0.read(b)
        }
    }
    impl Write for Talk {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.1.write(b)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn reads_the_list_of_windows() -> Result<()> {
        let mut b = Vec::new();
        let n = |n: u32| n.to_ne_bytes().to_vec();
        send(&mut b, REGISTRY, 0, &[n(7), text("wl_seat"), n(9)].concat())?;
        send(&mut b, REGISTRY, 0, &[n(8), text(LIST), n(1)].concat())?;
        send(&mut b, FIRST, 0, &n(0))?;
        for (who, title) in [(0xff00_0000, "Home"), (0xff00_0001, "")] {
            send(&mut b, WINDOWS, 0, &n(who))?;
            send(&mut b, who, 4, &text(&format!("id-{who}")))?;
            send(&mut b, who, 2, &text(title))?;
            send(&mut b, who, 3, &text("revive-files"))?;
            send(&mut b, who, 1, &[])?;
        }
        send(&mut b, SECOND, 0, &n(0))?;
        let mut talk = Talk(Cursor::new(b), Vec::new());
        let all = windows(&mut talk)?;
        assert_eq!(all.len(), 2);
        assert_eq!(
            (all[0].title.as_str(), all[0].id.as_str()),
            ("Home", "id-4278190080")
        );
        assert_eq!(
            (all[1].title.as_str(), all[1].app.as_str()),
            ("", "revive-files")
        );
        assert!(talk.1.len().is_multiple_of(4));
        // Cut off in the middle: an error, not a crash.
        let cut = talk.0.into_inner();
        assert!(
            windows(&mut Talk(
                Cursor::new(cut[..cut.len() - 30].to_vec()),
                Vec::new()
            ))
            .is_err()
        );
        Ok(())
    }
}
