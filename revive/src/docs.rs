//! The handbook: part of the program and of every version, so it is there without internet.

use anyhow::{Context, Result};
use std::fs;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Name, what it is about, text. The window `help.qml` shows the same chapters.
const CHAPTERS: [(&str, &str, &str); 9] = [
    (
        "start",
        "First steps and installing",
        include_str!("../../docs/start.md"),
    ),
    (
        "desktop",
        "Keys, taskbar, our own apps, settings",
        include_str!("../../docs/desktop.md"),
    ),
    (
        "packages",
        "Installing, updating and undoing",
        include_str!("../../docs/packages.md"),
    ),
    (
        "choke",
        "When the PC gets stuck",
        include_str!("../../docs/choke.md"),
    ),
    (
        "repair",
        "When something is broken",
        include_str!("../../docs/repair.md"),
    ),
    (
        "server",
        "Services and security of a server",
        include_str!("../../docs/server.md"),
    ),
    (
        "addons",
        "Writing widgets and panels in Lua",
        include_str!("../../docs/addons.md"),
    ),
    (
        "inside",
        "How the system works, for developers and AI agents",
        include_str!("../../docs/inside.md"),
    ),
    (
        "develop",
        "Changing, building and testing ReviveOS",
        include_str!("../../docs/develop.md"),
    ),
];

pub fn write(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    for (name, _, text) in CHAPTERS {
        fs::write(dir.join(format!("{name}.md")), text)?;
    }
    Ok(())
}

pub fn command(args: &[String]) -> Result<()> {
    let Some(name) = args.first() else {
        println!("Chapters:\n");
        for (name, about, _) in CHAPTERS {
            println!("  revive docs {name:<10} {about}");
        }
        println!("\nAs files: /run/current-system/docs");
        return Ok(());
    };
    let (_, _, text) = CHAPTERS
        .iter()
        .find(|(n, ..)| n == name)
        .with_context(|| format!("there is no chapter {name}. `revive docs` lists them"))?;
    if std::io::stdout().is_terminal()
        && let Ok(mut less) = Command::new("less")
            .arg("-FRX")
            .stdin(Stdio::piped())
            .spawn()
    {
        // Leaving `less` early closes the pipe, which is fine.
        if let Some(mut to) = less.stdin.take() {
            let _ = to.write_all(text.as_bytes());
        }
        less.wait()?;
        return Ok(());
    }
    print!("{text}");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_has_every_chapter_and_links_lead_somewhere() {
        let window = include_str!("../desktop/help.qml");
        for (name, _, text) in super::CHAPTERS {
            assert!(window.contains(&format!("[\"{name}\", ")), "{name}");
            for other in text.split("`revive docs ").skip(1) {
                let to = other.split('`').next().unwrap();
                assert!(super::CHAPTERS.iter().any(|(n, ..)| *n == to), "{to}");
            }
        }
    }
}
