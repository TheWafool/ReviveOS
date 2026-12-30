//! Closed-source apps may not be redistributed prebuilt, so they are put together on
//! this PC from the maker's own download. Nix's builder does that behind the scenes.

use crate::catalog::{Catalog, Package, hex};
use crate::store::{Entry, Store, base_name, base32};
use crate::sys::Mounted;
use crate::{store, sys};
use anyhow::{Context, Result, bail, ensure};
use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn from_base32(s: &str) -> Option<Vec<u8>> {
    const CHARS: &[u8] = b"0123456789abcdfghijklmnpqrsvwxyz";
    let mut out = vec![0u8; s.len() * 5 / 8];
    for (n, c) in s.bytes().rev().enumerate() {
        let d = CHARS.iter().position(|&x| x == c)? as u16;
        let (i, j) = (n * 5 / 8, n * 5 % 8);
        out[i] |= (d << j) as u8;
        let carry = (d >> (8 - j)) as u8;
        match out.get_mut(i + 1) {
            Some(b) => *b |= carry,
            None if carry != 0 => return None,
            None => {}
        }
    }
    Some(out)
}

/// Our list of packages in the form Nix's own database reads.
fn to_nix(store: &Store) -> Result<String> {
    let mut s = String::new();
    for e in store.entries() {
        let hash = e.hash.strip_prefix("sha256:").and_then(from_base32);
        let hash = hex(&hash.with_context(|| format!("bad hash for {}", e.name))?);
        s += &format!(
            "/nix/store/{}\n{hash}\n{}\n\n{}\n",
            e.name,
            e.size,
            e.refs.len()
        );
        for r in &e.refs {
            s += &format!("/nix/store/{r}\n");
        }
    }
    Ok(s)
}

fn from_nix(text: &str) -> Result<Vec<Entry>> {
    let mut l = text.lines();
    let mut out = Vec::new();
    while let Some(path) = l.next().filter(|p| !p.is_empty()) {
        let hash = l
            .next()
            .and_then(unhex)
            .context("unreadable package list")?;
        let size = l.next().context("unreadable package list")?.parse()?;
        let _maker = l.next();
        let count: usize = l.next().context("unreadable package list")?.parse()?;
        let refs = l
            .by_ref()
            .take(count)
            .map(|r| base_name(r).to_owned())
            .collect();
        out.push(Entry {
            name: base_name(path).to_owned(),
            hash: format!("sha256:{}", base32(&hash)),
            size,
            refs,
        });
    }
    Ok(out)
}

/// Runs programs of a system that may be mounted somewhere else.
struct Inside {
    root: PathBuf,
    _mounts: Vec<Mounted>,
}

const HOME: &str = "/nix/var/nix/home";

impl Inside {
    fn new(root: &Path) -> Result<Self> {
        let mut mounts = Vec::new();
        if root != Path::new("/") {
            mounts.push(Mounted::new("/dev", root.join("dev"), "", sys::BIND, "")?);
            mounts.push(Mounted::new("proc", root.join("proc"), "proc", 0, "")?);
            mounts.push(Mounted::new("tmpfs", root.join("run"), "tmpfs", 0, "")?);
            fs::create_dir_all(root.join("etc"))?;
            fs::create_dir_all(root.join("tmp"))?;
            fs::copy("/etc/resolv.conf", root.join("etc/resolv.conf"))?;
        }
        Ok(Self {
            root: root.to_owned(),
            _mounts: mounts,
        })
    }

    fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut c = if self.root == Path::new("/") {
            Command::new(program)
        } else {
            let mut c = Command::new("/proc/self/exe");
            c.arg("inside").arg(&self.root).arg(program);
            c
        };
        c.args(args).env("HOME", HOME);
        c
    }

    fn text(&self, program: &str, args: &[&str], input: &str) -> Result<String> {
        if self.root == Path::new("/") {
            return sys::feed(program, args, input);
        }
        let root = self.root.to_string_lossy();
        let mut all = vec!["inside", &*root, program];
        all.extend(args);
        sys::feed("/proc/self/exe", &all, input)
    }
}

/// Becomes another program that sees `root` as the whole system. `chroot` is not enough:
/// Linux does not let a program that was locked in that way build its own sandbox.
pub fn enter(args: &[String]) -> Result<()> {
    let [root, program, rest @ ..] = args else {
        bail!("nothing to run");
    };
    // SAFETY: a plain call without pointers.
    let r = unsafe { libc::unshare(libc::CLONE_NEWNS) };
    ensure!(
        r == 0,
        "making a separate view: {}",
        io::Error::last_os_error()
    );
    let top = Path::new("/");
    sys::mount("", top, "", libc::MS_REC | libc::MS_PRIVATE, "")?;
    std::env::set_current_dir(root)?;
    sys::mount(".", top, "", libc::MS_MOVE, "")?;
    std::os::unix::fs::chroot(".")?;
    std::env::set_current_dir("/")?;
    let e = Command::new(program).args(rest).exec();
    Err(e).with_context(|| format!("starting {program}"))
}

/// Builds closed-source packages and returns where they ended up.
pub fn assemble(store: &mut Store, catalog: &Catalog, p: &Package) -> Result<Vec<String>> {
    let nix = catalog.find(&["nix".into()])?.remove(0);
    store.fetch(&nix.paths)?;
    let bin = nix
        .paths
        .iter()
        // A link that only leads somewhere inside that system, so it must not be followed.
        .find(|p| fs::symlink_metadata(store.on_disk(p).join("bin/nix")).is_ok())
        .context("the tool that assembles packages is incomplete")?;
    crate::say!(
        "Assembling {} on this PC. This can take a few minutes.",
        p.name
    );
    let root = store.root().to_owned();
    let work = root.join("nix/var/nix");
    let inside = Inside::new(&root)?;
    // Its database is rebuilt from ours every time, so ours stays the only truth.
    store::remove(&work)?;
    fs::create_dir_all(work.join("home"))?;
    let tool = |n: &str| format!("{bin}/bin/{n}");
    inside.text(&tool("nix-store"), &["--load-db"], &to_nix(store)?)?;
    let expr = format!(
        "let p = import (fetchTarball \"{}\") {{ config.allowUnfree = true; }}; in map (o: p.{name}.${{o}}) (p.{name}.meta.outputsToInstall or [ \"out\" ])",
        catalog.header.nixpkgs,
        name = p.name
    );
    let cacert = &catalog.header.base.cacert;
    let out = inside
        .command(&tool("nix"), &["build", "--impure", "--no-link", "--print-out-paths", "--expr", &expr])
        .env("NIX_SSL_CERT_FILE", format!("{cacert}/etc/ssl/certs/ca-bundle.crt"))
        .env(
            "NIX_CONFIG",
            "experimental-features = nix-command\nbuild-users-group =\nsandbox = true\nmax-jobs = 2\nwarn-dirty = false",
        )
        .env("NIXPKGS_ALLOW_UNFREE", "1")
        .stdin(Stdio::null())
        .stderr(if crate::window::is_open() {
            Stdio::piped()
        } else {
            Stdio::inherit()
        })
        .output()?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why.lines().rev().find(|l| l.contains("error"));
        bail!(
            "it could not be assembled: {}",
            why.unwrap_or("no reason was given").trim()
        );
    }
    let paths: Vec<String> = String::from_utf8(out.stdout)?
        .lines()
        .map(str::to_owned)
        .collect();
    ensure!(!paths.is_empty(), "{} produced nothing", p.name);
    let mut args = vec!["-qR"];
    args.extend(paths.iter().map(String::as_str));
    let all = inside.text(&tool("nix-store"), &args, "")?;
    let mut args = vec!["--dump-db"];
    args.extend(all.lines());
    store.adopt(from_nix(&inside.text(&tool("nix-store"), &args, "")?)?)?;
    store::remove(&work)?;
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_convert_both_ways() {
        let bytes: Vec<u8> = (0..32).map(|i| i * 7 + 1).collect();
        assert_eq!(from_base32(&base32(&bytes)).unwrap(), bytes);
        assert_eq!(unhex(&hex(&bytes)).unwrap(), bytes);
    }

    #[test]
    fn reads_nix_lists() {
        let h = "00".repeat(32);
        let t =
            format!("/nix/store/a-x\n{h}\n10\n\n1\n/nix/store/b-y\n/nix/store/b-y\n{h}\n5\n\n0\n");
        let e = from_nix(&t).unwrap();
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].refs, ["b-y"]);
        assert_eq!(e[1].size, 5);
    }
}
