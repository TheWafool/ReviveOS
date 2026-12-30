//! The desktop: its files, services, login screen and session. The parts we did not write
//! come from Nixpkgs as one package; ours are in revive/desktop and travel in this program.

use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::os::unix::fs::symlink;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

pub const PACKAGE: &str = "revive-desktop";
const HERE: &str = "/run/current-system/desktop";

/// Everything in revive/desktop, by name.
const FILES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/desktop.rs"));

/// The games are part of our program, because they are tiny. This package only makes them appear.
/// Our own apps that can be chosen: the package, its folder with menu entries, and what it is.
/// The program has them all, the package only makes them appear.
pub const CHOICES: [(&str, &str, &str); 3] = [
    (
        "revive-games",
        "games",
        "Chess, Solitaire, FreeCell, Spider, Hearts, Minesweeper, pinball, blackjack and poker",
    ),
    ("revive-music", "music", "Music player and internet radio"),
    (
        "revive-accessories",
        "small",
        "Calculator, Paint and a sound recorder",
    ),
];

pub fn write(dir: &Path, chosen: impl Fn(&str) -> bool) -> Result<()> {
    for (name, data) in FILES {
        let left_out = |(package, folder, _): &(&str, &str, &str)| {
            name.starts_with(&format!("{folder}/applications/")) && !chosen(package)
        };
        if CHOICES.iter().any(left_out) {
            continue;
        }
        let to = dir.join(name);
        fs::create_dir_all(to.parent().unwrap_or(dir))?;
        fs::write(&to, data)?;
    }
    fs::write(
        dir.join("greetd.toml"),
        format!(
            "[terminal]\nvt = 1\n\n[default_session]\nuser = \"greeter\"\ncommand = \"labwc -C {HERE}/login\"\n"
        ),
    )?;
    Ok(())
}

pub fn add_units(run: &Path) -> Result<()> {
    let units = run.join("systemd/system");
    // If the login screen keeps failing, the usual text login takes its place.
    fs::write(
        units.join("revive-login.service"),
        format!(
            "[Unit]\nDescription=Login screen\nAfter=systemd-user-sessions.service systemd-logind.service dbus.service\nWants=dbus.service\nConflicts=getty@tty1.service\nAfter=getty@tty1.service\nStartLimitIntervalSec=60\nStartLimitBurst=4\nOnFailure=getty@tty1.service\n\n[Service]\nExecStartPre=-/run/current-system/bin/revive splash-stop\nExecStart=/run/current-system/sw/bin/greetd --config {HERE}/greetd.toml\nRestart=always\nRestartMode=direct\nRestartSec=1\nIgnoreSIGPIPE=no\nSendSIGHUP=yes\nTimeoutStopSec=10\nKeyringMode=shared\nTTYPath=/dev/tty1\nTTYReset=yes\nTTYVHangup=yes\n"
        ),
    )?;
    fs::write(
        run.join("sysusers.d/revive-desktop.conf"),
        "u greeter - \"Login screen\" /var/lib/greeter /run/current-system/sw/bin/bash\n",
    )?;
    fs::write(
        run.join("tmpfiles.d/revive-desktop.conf"),
        "d /var/lib/greeter 0700 greeter greeter -\nd /var/lib/bluetooth 0700 root root -\nd /var/lib/upower 0755 root root -\nd /var/lib/udisks2 0700 root root -\n",
    )?;
    crate::store::remove(&units.join("getty.target.wants/getty@tty1.service"))?;
    let link = |dir: &str, place: &str, unit: &str| -> Result<()> {
        let dir = run.join(dir);
        if !dir.join(unit).exists() && fs::symlink_metadata(dir.join(unit)).is_err() {
            return Ok(());
        }
        let to = dir.join(place);
        crate::store::remove(&to)?;
        fs::create_dir_all(to.parent().unwrap_or(&dir))?;
        let up = "../".repeat(place.matches('/').count());
        symlink(format!("{up}{unit}"), &to).with_context(|| format!("turning on {unit}"))
    };
    for (dir, place, unit) in [
        ("systemd/system", "default.target", "graphical.target"),
        (
            "systemd/system",
            "graphical.target.wants/revive-login.service",
            "revive-login.service",
        ),
        (
            "systemd/system",
            "bluetooth.target.wants/bluetooth.service",
            "bluetooth.service",
        ),
        (
            "systemd/system",
            "dbus-org.bluez.service",
            "bluetooth.service",
        ),
        (
            "systemd/user",
            "sockets.target.wants/dbus.socket",
            "dbus.socket",
        ),
        (
            "systemd/user",
            "sockets.target.wants/pipewire.socket",
            "pipewire.socket",
        ),
        (
            "systemd/user",
            "sockets.target.wants/pipewire-pulse.socket",
            "pipewire-pulse.socket",
        ),
        (
            "systemd/user",
            "pipewire.service.wants/wireplumber.service",
            "wireplumber.service",
        ),
        (
            "systemd/user",
            "pipewire-session-manager.service",
            "wireplumber.service",
        ),
    ] {
        link(dir, place, unit)?;
    }
    Ok(())
}

/// The usual folders in a new home.
fn folders(home: &Path) {
    let names = [
        "Desktop",
        "Documents",
        "Downloads",
        "Music",
        "Pictures",
        "Videos",
    ];
    let list = home.join(".config/user-dirs.dirs");
    if list.exists() {
        return;
    }
    let mut text = String::new();
    for n in names {
        let _ = fs::create_dir_all(home.join(n));
        let key = if n == "Downloads" {
            "DOWNLOAD"
        } else {
            &n.to_uppercase()
        };
        text += &format!("XDG_{key}_DIR=\"$HOME/{n}\"\n");
    }
    let _ = fs::create_dir_all(home.join(".config"));
    let _ = fs::write(list, text);
}

/// Starts one of our own windows, such as the Control Center.
/// Sends a word to one of our running windows. False if it does not run.
fn call(file: &str, words: &[&str]) -> bool {
    Command::new("quickshell")
        .args(["-p", file, "ipc", "call"])
        .args(words)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn app(args: &[String]) -> Result<()> {
    let Some((name, rest)) = args.split_first() else {
        bail!("which app?")
    };
    ensure!(
        name.chars().all(|c| c.is_ascii_lowercase()),
        "there is no app {name}"
    );
    let file = format!("{HERE}/{name}.qml");
    ensure!(Path::new(&file).exists(), "there is no app {name}");
    // One player window is enough: the running one plays the files and comes to the front.
    if name == "music" && call(&file, &["window", "up"]) {
        if !rest.is_empty() {
            crate::music::command(rest)?;
        }
        call(&format!("{HERE}/shell.qml"), &["music", "show"]);
        return Ok(());
    }
    let e = Command::new("quickshell")
        .args(["-p", &file])
        .env("QS_ICON_THEME", "breeze-dark")
        .env("REVIVE_ARGS", rest.join("\n"))
        .exec();
    Err(e).with_context(|| format!("starting {name}"))
}

/// Takes a picture of the screen, or of an area chosen with the mouse.
fn shot(area: bool) -> Result<()> {
    let out = |c: &mut Command| -> Result<String> {
        let o = c.output().context("taking the picture")?;
        ensure!(o.status.success(), "no picture was taken");
        Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let home = std::env::var("HOME").context("no home folder")?;
    let dir = Path::new(&home).join("Pictures/Screenshots");
    fs::create_dir_all(&dir)?;
    let name = out(Command::new("date").arg("+%Y-%m-%d %H-%M-%S.png"))?;
    let file = dir.join(name);
    let mut grim = Command::new("grim");
    if area {
        // Esc ends the choice without a picture.
        let Ok(place) = out(&mut Command::new("slurp")) else {
            return Ok(());
        };
        grim.args(["-g", &place]);
    }
    out(grim.arg(&file))?;
    let copy = "wl-copy --type image/png < \"$1\"";
    let _ = Command::new("sh")
        .args(["-c", copy, "sh"])
        .arg(&file)
        .status();
    let picked = out(Command::new("notify-send")
        .args(["-a", "Screenshot", "-t", "8000", "-i"])
        .arg(&file)
        .args(["-A", "default=Open", "Screenshot saved"])
        .arg("Also copied, ready to paste."))
    .unwrap_or_default();
    if picked == "default" {
        Command::new("xdg-open").arg(&file).status()?;
    }
    Ok(())
}

/// Puts an app's icon on the desktop.
fn keep(id: &str) -> Result<()> {
    ensure!(!id.contains('/'), "not an app");
    let dirs = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let home = std::env::var("HOME").context("no home folder")?;
    let own = format!("{home}/.local/share");
    let name = format!("{id}.desktop");
    let from = std::iter::once(own.as_str())
        .chain(dirs.split(':'))
        .map(|d| Path::new(d).join("applications").join(&name))
        .find(|p| p.exists())
        .with_context(|| format!("{id} is not installed"))?;
    let to = Path::new(&home).join("Desktop");
    fs::create_dir_all(&to)?;
    fs::write(to.join(&name), fs::read(from)?)?;
    Ok(())
}

/// Menu entries and icons of the built-in apps. They come first.
pub fn data_dirs() -> String {
    ["data", "games", "music", "small"]
        .map(|d| format!("{HERE}/{d}"))
        .join(":")
}

/// Starts the desktop for the user who just logged in.
pub fn session() -> Result<()> {
    if let Some(home) = std::env::var_os("HOME") {
        folders(Path::new(&home));
    }
    let mut data = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    // The login shell sets this, unless the user has changed its settings.
    if !data.contains(HERE) {
        data = format!("{}:{data}", data_dirs());
    }
    // A copy, because addons can add shortcuts to it.
    let config = crate::addon::runtime_labwc()?;
    fs::create_dir_all(&config)?;
    for e in fs::read_dir(format!("{HERE}/labwc"))? {
        let e = e?;
        fs::write(config.join(e.file_name()), fs::read(e.path())?)
            .context("preparing the desktop's settings")?;
    }
    let done = Command::new("labwc")
        .env("XDG_DATA_DIRS", data)
        .args(["-m", "-C"])
        .arg(&config)
        .env("XDG_CURRENT_DESKTOP", "Revive:wlroots")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("QT_QPA_PLATFORM", "wayland;xcb")
        .env("NIXOS_OZONE_WL", "1")
        .status()
        .context("starting the desktop")?;
    let _ = Command::new("systemctl")
        .args(["--user", "stop", "labwc-session.target"])
        .status();
    ensure!(done.success(), "the desktop ended with an error");
    Ok(())
}

/// Tells background services, such as file choosers, that the desktop is up and where.
fn announce() {
    // The desktop only notices new Flathub apps if their folder is there from the start.
    if let Some(home) = std::env::var_os("HOME") {
        let apps = Path::new(&home).join(".local/share/flatpak/exports/share/applications");
        let _ = fs::create_dir_all(apps);
    }
    // The login opened the store of saved passwords. It closes after two minutes unless it is
    // told that a session has begun, and apps would then ask for a password of their own.
    let _ = Command::new("gnome-keyring-daemon")
        .args(["--start", "--components=secrets"])
        .stdout(std::process::Stdio::null())
        .status();
    let names = [
        "import-environment",
        // Without these, apps opened by other apps are not found.
        "PATH",
        "XDG_DATA_DIRS",
        "XDG_CONFIG_DIRS",
        "WAYLAND_DISPLAY",
        "DISPLAY",
        "XDG_CURRENT_DESKTOP",
        "XDG_SESSION_TYPE",
    ];
    for args in [
        names.as_slice(),
        &["start", "--no-block", "labwc-session.target"],
    ] {
        let _ = Command::new("systemctl").arg("--user").args(args).status();
    }
}

/// Apps are dark like the desktop, unless the user has chosen something else.
fn dark() {
    let key = "/org/gnome/desktop/interface/color-scheme";
    let set = Command::new("dconf").args(["read", key]).output();
    if set.is_ok_and(|o| o.status.success() && o.stdout.is_empty()) {
        let _ = Command::new("dconf")
            .args(["write", key, "'prefer-dark'"])
            .status();
    }
}

/// Says once what Revive repaired on its own.
fn repaired() -> Result<()> {
    let Ok(text) = fs::read_to_string("/var/lib/revive/last-repair.txt") else {
        return Ok(());
    };
    let home = std::env::var_os("HOME").context("no home folder")?;
    let seen = Path::new(&home).join(".local/state/revive/seen-repair");
    if fs::read_to_string(&seen).is_ok_and(|s| s == text) {
        return Ok(());
    }
    let what: Vec<&str> = text
        .lines()
        .skip(1)
        .map(|l| l.trim_start_matches([' ', '-']))
        .filter(|l| !l.is_empty())
        .collect();
    let status = Command::new("notify-send")
        .args(["-a", "Revive", "-u", "critical", "-i", "tools", "--"])
        .args(["Revive repaired this PC", &what.join("\n")])
        .status()
        .context("showing the message")?;
    ensure!(status.success(), "the message could not be shown");
    fs::create_dir_all(seen.parent().unwrap_or(Path::new("/")))?;
    fs::write(&seen, text)?;
    Ok(())
}

/// Small tasks the desktop's own settings call for.
pub fn run(args: &[String]) -> Result<()> {
    let shell = format!("{HERE}/shell.qml");
    let login = format!("{HERE}/login.qml");
    let unit;
    let words: Vec<&str> = match args.first().map(String::as_str) {
        Some("shell") => {
            announce();
            dark();
            vec!["quickshell", "-p", &shell]
        }
        Some("login") => vec!["quickshell", "-p", &login],
        Some("start") => vec!["quickshell", "-p", &shell, "ipc", "call", "start", "toggle"],
        Some("edit") => vec!["quickshell", "-p", &shell, "ipc", "call", "start", "edit"],
        Some("lock") => vec!["quickshell", "-p", &shell, "ipc", "call", "lock", "lock"],
        Some("media") if args.len() == 2 => {
            vec![
                "quickshell",
                "-p",
                &shell,
                "ipc",
                "call",
                "music",
                "key",
                &args[1],
            ]
        }
        Some("repaired") => return repaired(),
        Some("files") => vec!["revive", "app", "files"],
        Some("shot") => return shot(args.get(1).is_some_and(|a| a == "area")),
        Some("keep") => return keep(args.get(1).context("which app?")?),
        // Every app gets a group of its own, so the guard can hold a greedy one back.
        Some("open") if args.len() > 2 => {
            let id: String = args[1]
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || "._".contains(*c))
                .collect();
            unit = format!("--unit=app-{id}-{}.scope", std::process::id());
            let mut w = vec![
                "systemd-run",
                "--user",
                "--scope",
                "--quiet",
                "--collect",
                "--slice=app.slice",
                &unit,
                "--",
            ];
            w.extend(args[2..].iter().map(String::as_str));
            w
        }
        _ => bail!("nothing to do"),
    };
    let e = Command::new(words[0])
        .args(&words[1..])
        .env("QS_ICON_THEME", "breeze-dark")
        .exec();
    Err(e).with_context(|| format!("starting {}", words[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_included() {
        for want in ["shell.qml", "login.qml", "labwc/rc.xml", "login/autostart"] {
            assert!(FILES.iter().any(|(n, _)| *n == want), "{want} is missing");
        }
    }
}
