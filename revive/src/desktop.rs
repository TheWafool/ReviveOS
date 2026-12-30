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

macro_rules! ours {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_bytes!(concat!("../desktop/", $name)).as_slice())),*]
    };
}

const FILES: [(&str, &[u8]); 15] = ours![
    "Theme.qml",
    "Label.qml",
    "Press.qml",
    "Taskbar.qml",
    "StartMenu.qml",
    "Choke.qml",
    "shell.qml",
    "login.qml",
    "logo.svg",
    "start.svg",
    "wallpaper.svg",
    "labwc/rc.xml",
    "labwc/themerc-override",
    "labwc/autostart",
    "login/rc.xml",
];

pub fn write(dir: &Path) -> Result<()> {
    for (name, data) in FILES {
        let to = dir.join(name);
        fs::create_dir_all(to.parent().unwrap_or(dir))?;
        fs::write(&to, data)?;
    }
    fs::write(dir.join("login/autostart"), "exec revive desk login\n")?;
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

/// Starts the desktop for the user who just logged in.
pub fn session() -> Result<()> {
    let done = Command::new("labwc")
        .args(["-m", "-C", &format!("{HERE}/labwc")])
        .env("XDG_CURRENT_DESKTOP", "Revive:wlroots")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("QS_ICON_THEME", "breeze-dark")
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
    let names = [
        "import-environment",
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

/// Small tasks the desktop's own settings call for.
pub fn run(args: &[String]) -> Result<()> {
    let shell = format!("{HERE}/shell.qml");
    let login = format!("{HERE}/login.qml");
    let unit;
    let words: Vec<&str> = match args.first().map(String::as_str) {
        Some("shell") => {
            announce();
            vec!["quickshell", "-p", &shell]
        }
        Some("login") => vec!["quickshell", "-p", &login],
        Some("start") => vec!["quickshell", "-p", &shell, "ipc", "call", "start", "toggle"],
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
    let e = Command::new(words[0]).args(&words[1..]).exec();
    Err(e).with_context(|| format!("starting {}", words[0]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_is_included() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("desktop");
        for e in fs::read_dir(dir).unwrap() {
            let name = e.unwrap().file_name().into_string().unwrap();
            if name.ends_with(".qml") || name.ends_with(".svg") {
                assert!(FILES.iter().any(|(n, _)| *n == name), "{name} is missing");
            }
        }
    }
}
