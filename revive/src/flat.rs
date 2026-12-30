//! Apps from Flathub, for what Nixpkgs does not have. They belong to one user, need no
//! administrator rights and run in Flatpak's sandbox. Flatpak does the work.

use crate::ui::{self, size};
use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::fs;
use std::process::Command;

/// How the catalog marks them: `flathub:org.videolan.VLC`.
pub const MARK: &str = "flathub:";
/// Flathub's address and the key it signs with.
const REPO: &str = include_str!("flathub.flatpakrepo");

fn flatpak(args: &[&str]) -> Command {
    let mut c = Command::new("flatpak");
    // `--user` belongs right after flatpak's own command word.
    c.arg(args[0]).arg("--user").args(&args[1..]);
    c
}

fn text(args: &[&str]) -> Result<String> {
    let o = flatpak(args).output().context("starting flatpak")?;
    ensure!(
        o.status.success(),
        "{}",
        String::from_utf8_lossy(&o.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn run(args: &[&str]) -> Result<()> {
    let done = flatpak(args).status().context("starting flatpak")?;
    ensure!(done.success(), "flatpak could not finish");
    Ok(())
}

fn ids(names: &[String]) -> Result<Vec<&str>> {
    names
        .iter()
        .map(|n| {
            let id = n.strip_prefix(MARK).unwrap_or(n);
            let fine = !id.starts_with('-')
                && id.contains('.')
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c));
            ensure!(fine, "{n} is not the name of a Flathub app");
            Ok(id)
        })
        .collect()
}

/// Without this, Flatpak downloads Flathub's list of all apps, 54 MB, before every update. Our
/// store has its own.
const NO_LIST: &str = "--no-enumerate";

/// Adds Flathub for this user, the first time it is needed.
fn ready() -> Result<()> {
    if text(&["remotes", "--columns=name"])?
        .lines()
        .any(|l| l.trim() == "flathub")
    {
        return Ok(());
    }
    let dir = std::env::var("XDG_RUNTIME_DIR").context("log in first")?;
    let file = format!("{dir}/flathub.flatpakrepo");
    fs::write(&file, REPO)?;
    let done = run(&["remote-add", "--if-not-exists", NO_LIST, "flathub", &file]);
    let _ = fs::remove_file(&file);
    done.context("adding Flathub")
}

fn not_root() -> Result<()> {
    if crate::sys::is_root() {
        bail!("apps from Flathub belong to one user: run this without sudo");
    }
    Ok(())
}

pub fn install(names: &[String]) -> Result<()> {
    not_root()?;
    let ids = ids(names)?;
    ready()?;
    let mut args = vec!["install", "-y", "--noninteractive", "flathub"];
    args.extend(&ids);
    run(&args)?;
    ui::good(&format!("Installed {}.", ids.join(", ")));
    Ok(())
}

pub fn remove(names: &[String]) -> Result<()> {
    not_root()?;
    let ids = ids(names)?;
    let mut args = vec!["uninstall", "-y", "--noninteractive"];
    args.extend(&ids);
    run(&args)?;
    // Shared parts that nothing needs any more. The app is gone either way.
    let _ = run(&["uninstall", "-y", "--noninteractive", "--unused"]);
    ui::good(&format!("Removed {}.", ids.join(", ")));
    Ok(())
}

/// Name and version of every app this user has from Flathub.
pub fn list() -> Vec<(String, String)> {
    if crate::sys::is_root() {
        return Vec::new();
    }
    // Without Flatpak on this PC there are none.
    text(&["list", "--app", "--columns=application,version"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let id = p.next().filter(|i| i.contains('.'))?;
            Some((
                format!("{MARK}{id}"),
                p.next().unwrap_or_default().to_owned(),
            ))
        })
        .collect()
}

pub fn update() -> Result<()> {
    if list().is_empty() {
        return Ok(());
    }
    // Also for those who added it before this was there.
    let _ = run(&["remote-modify", NO_LIST, "flathub"]);
    run(&["update", "-y", "--noninteractive"])
}

/// What an app would download and take on the disk, and the size of the shared parts it needs
/// (`shared`) if this user does not have them yet.
pub fn cost(name: &str) -> Result<serde_json::Value> {
    let names = [name.to_owned()];
    let id = ids(&names)?[0];
    ready()?;
    let info = text(&["remote-info", "flathub", id])?;
    let down = field(&info, "Download").context("no size")?;
    let disk = field(&info, "Installed").context("no size")?;
    let shared = field(&info, "Runtime")
        .filter(|r| text(&["info", r]).is_err())
        .and_then(|r| text(&["remote-info", "flathub", r]).ok())
        .and_then(|i| field(&i, "Download").map(plain_size));
    Ok(json!({"down": plain_size(down), "disk": plain_size(disk), "shared": shared}))
}

/// One line of what `flatpak remote-info` says, such as `Download: 79.4 MB`.
fn field<'a>(info: &'a str, key: &str) -> Option<&'a str> {
    info.lines().find_map(|l| {
        let (name, value) = l.trim().split_once(':')?;
        name.starts_with(key).then(|| value.trim())
    })
}

/// Flatpak writes "79.4 MB" with a special space. We round like everywhere else.
fn plain_size(s: &str) -> String {
    let s = s.replace('\u{a0}', " ");
    let Some((n, unit)) = s.split_once(' ') else {
        return s;
    };
    let by = match unit.trim() {
        "GB" => 1e9,
        "MB" => 1e6,
        "kB" => 1e3,
        _ => return s.clone(),
    };
    n.parse::<f64>()
        .map_or(s.clone(), |n| size((n * by) as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_app_names_reach_flatpak() {
        let one = |n: &str| ids(&[n.to_owned()]).map(|v| v[0].to_owned());
        assert_eq!(one("flathub:org.a-b.C").unwrap(), "org.a-b.C");
        assert!(one("flathub:--system").is_err());
        assert!(one("flathub:a b.c").is_err());
        assert!(one("flathub:plain").is_err());
    }

    #[test]
    fn sizes_look_like_ours() {
        assert_eq!(plain_size("79.4\u{a0}MB"), size(79_400_000));
        assert_eq!(plain_size("strange"), "strange");
    }
}
