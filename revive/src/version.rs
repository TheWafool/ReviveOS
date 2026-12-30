//! Numbered versions of the whole system. Every change makes a new one next to the
//! old ones, so going back is switching a link.

use crate::catalog::Base;
use crate::store::{self, Store, write_atomic};
use crate::sys;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Component, Path, PathBuf};

pub const KEEP: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub version: String,
    pub paths: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Version {
    pub number: u32,
    /// Number of the boot file this belongs to. Only changes with the base system.
    pub system: u32,
    pub created: u64,
    pub reason: String,
    pub catalog: u64,
    pub base: Base,
    pub apps: Vec<App>,
}

impl Version {
    pub fn paths(&self) -> Vec<String> {
        let mut v = self.base.paths();
        v.extend(self.apps.iter().flat_map(|a| a.paths.iter().cloned()));
        v
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A ReviveOS system found at `root`: "/" when running, or a mounted disk.
#[derive(Clone, Debug)]
pub struct System {
    pub root: PathBuf,
}

impl System {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn is_live(&self) -> bool {
        self.root == Path::new("/")
    }

    fn versions(&self) -> PathBuf {
        self.root.join("nix/revive/versions")
    }

    pub fn dir(&self, number: u32) -> PathBuf {
        self.versions().join(number.to_string())
    }

    pub fn exists(&self) -> bool {
        self.versions().is_dir()
    }

    pub fn load(&self, number: u32) -> Result<Version> {
        let path = self.dir(number).join("version.json");
        let text = fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_slice(&text).with_context(|| format!("version {number} is damaged"))
    }

    /// All readable versions, oldest first. Damaged ones are skipped.
    pub fn list(&self) -> Result<Vec<Version>> {
        let mut v = Vec::new();
        for e in fs::read_dir(self.versions()).context("no ReviveOS versions here")? {
            if let Ok(n) = e?.file_name().to_string_lossy().parse()
                && let Ok(x) = self.load(n)
            {
                v.push(x);
            }
        }
        v.sort_by_key(|v: &Version| v.number);
        Ok(v)
    }

    pub fn current(&self) -> Result<Version> {
        let link = self.root.join("nix/revive/current");
        let n = fs::read_link(&link)
            .ok()
            .and_then(|t| t.file_name()?.to_str()?.parse().ok());
        if let Some(v) = n.and_then(|n| self.load(n).ok()) {
            return Ok(v);
        }
        // The link is lost or points to a damaged version: use the newest good one.
        self.list()?.pop().context("no usable version is left")
    }

    pub fn set_current(&self, number: u32) -> Result<()> {
        self.load(number)?;
        let dir = self.root.join("nix/revive");
        relink(
            Path::new(&format!("versions/{number}")),
            &dir.join("current"),
        )?;
        store::sync(&dir)
    }

    pub fn next_number(&self) -> Result<u32> {
        let mut max = 0;
        if self.exists() {
            for e in fs::read_dir(self.versions())? {
                let name = e?.file_name().to_string_lossy().into_owned();
                max = max.max(name.trim_start_matches(".new-").parse().unwrap_or(0));
            }
        }
        Ok(max + 1)
    }

    /// Writes a new version's folder. Its packages must already be in the store.
    pub fn create(&self, v: &Version, tool: &Path) -> Result<()> {
        let own = Path::new("/proc/self/exe");
        if fs::read(tool).ok() == fs::read(own).ok() {
            return self.make(v, tool);
        }
        // Only a version's own program knows how it is made up. This also shows that the
        // program works before anything depends on it.
        let tool = tool.to_string_lossy();
        let root = self.root.to_string_lossy();
        sys::feed(&tool, &["make-version", &root], &serde_json::to_string(v)?)
            .context("the new version could not be made")?;
        Ok(())
    }

    pub fn make_from(&self, input: impl std::io::Read) -> Result<()> {
        let v: Version = serde_json::from_reader(input).context("reading the new version")?;
        self.make(&v, Path::new("/proc/self/exe"))
    }

    /// `create`, for a version that uses this program itself.
    pub fn make(&self, v: &Version, tool: &Path) -> Result<()> {
        let tmp = self.versions().join(format!(".new-{}", v.number));
        store::remove(&tmp)?;
        fs::create_dir_all(&tmp)?;
        let mut all = vec![v.base.systemd.clone()];
        all.extend(v.base.packages.iter().cloned());
        all.extend(v.apps.iter().flat_map(|a| a.paths.iter().cloned()));

        let find = |sub: &str| -> Vec<PathBuf> {
            all.iter()
                .map(|p| Path::new(p).join(sub))
                .filter(|p| self.real(p).is_some_and(|r| self.at(&r).is_dir()))
                .collect()
        };
        let sw = tmp.join("sw");
        let mut bin = find("bin");
        for s in find("sbin") {
            let same = |b: &PathBuf| self.real(b) == self.real(&s);
            if !bin.iter().any(same) {
                bin.push(s);
            }
        }
        self.merge(&bin, &sw.join("bin"), &[])?;
        symlink("bin", sw.join("sbin"))?;
        self.merge(
            &find("share"),
            &sw.join("share"),
            &["doc", "info", "gtk-doc"],
        )?;
        self.index_types(&sw.join("share/applications"))?;
        self.merge(&find("etc/xdg"), &sw.join("etc/xdg"), &[])?;
        self.merge(&find("lib/locale"), &sw.join("lib/locale"), &[])?;
        self.merge(&find("lib/firmware"), &sw.join("lib/firmware"), &[])?;
        self.merge(
            &find("etc/dbus-1/system.d"),
            &sw.join("etc/dbus-1/system.d"),
            &[],
        )?;
        self.merge(&find("lib/security"), &sw.join("lib/security"), &[])?;
        self.merge(&find("lib/polkit-1"), &sw.join("lib/polkit-1"), &[])?;
        if v.apps.iter().any(|a| a.name == crate::desktop::PACKAGE) {
            // Graphics drivers. Every program looks for them in /run/opengl-driver.
            let has = |p: &&String, sub: &str| {
                let dir = Path::new(p.as_str()).join(sub);
                self.real(&dir).is_some()
            };
            let drivers: Vec<PathBuf> = all
                .iter()
                .filter(|p| has(p, "lib/dri") || has(p, "share/vulkan/icd.d"))
                .map(PathBuf::from)
                .collect();
            for sub in ["lib", "share"] {
                let dirs: Vec<PathBuf> = drivers
                    .iter()
                    .map(|d| d.join(sub))
                    .filter(|d| self.real(d).is_some())
                    .collect();
                self.merge(&dirs, &tmp.join("graphics").join(sub), &[])?;
            }
            crate::desktop::write(&tmp.join("desktop"), |n| v.apps.iter().any(|a| a.name == n))?;
            for part in ["data", "games", "music", "small"] {
                self.index_types(&tmp.join("desktop").join(part).join("applications"))?;
            }
        }

        // Everything systemd and udev read at runtime, gathered from all packages.
        let run = tmp.join("run");
        let sets: [(&str, &[&str]); 7] = [
            (
                "systemd/system",
                &[
                    "example/systemd/system",
                    "etc/systemd/system",
                    "lib/systemd/system",
                ],
            ),
            (
                "systemd/user",
                &[
                    "example/systemd/user",
                    "etc/systemd/user",
                    "lib/systemd/user",
                    "share/systemd/user",
                ],
            ),
            ("tmpfiles.d", &["example/tmpfiles.d", "lib/tmpfiles.d"]),
            ("sysusers.d", &["example/sysusers.d", "lib/sysusers.d"]),
            ("sysctl.d", &["example/sysctl.d", "lib/sysctl.d"]),
            (
                "modules-load.d",
                &["example/modules-load.d", "lib/modules-load.d"],
            ),
            ("udev/rules.d", &["lib/udev/rules.d", "etc/udev/rules.d"]),
        ];
        for (to, from) in sets {
            let dirs: Vec<PathBuf> = from.iter().flat_map(|f| find(f)).collect();
            self.merge(&dirs, &run.join(to), &["README"])?;
        }
        crate::etc::add_units(&run)?;
        crate::services::add(&run, &v.apps)?;
        if tmp.join("desktop").exists() {
            crate::desktop::add_units(&run)?;
        }

        symlink(&v.base.systemd, tmp.join("systemd"))?;
        symlink(&v.base.kernel, tmp.join("kernel"))?;
        // The kernel module tools in Nixpkgs look for this name.
        symlink(&v.base.modules, tmp.join("kernel-modules"))?;
        symlink(&v.base.glibc, tmp.join("glibc"))?;
        crate::docs::write(&tmp.join("docs"))?;
        symlink(&v.base.tzdata, tmp.join("tzdata"))?;
        symlink(&v.base.cacert, tmp.join("cacert"))?;
        fs::create_dir(tmp.join("bin"))?;
        fs::copy(tool, tmp.join("bin/revive"))
            .with_context(|| format!("copying {}", tool.display()))?;
        symlink("revive", tmp.join("bin/pkg"))?;
        for name in ["revive", "pkg"] {
            let to = sw.join("bin").join(name);
            store::remove(&to)?;
            symlink(format!("/run/current-system/bin/{name}"), to)?;
        }
        write_atomic(&tmp.join("version.json"), &serde_json::to_vec_pretty(v)?)?;
        store::sync(&tmp)?;
        let dir = self.dir(v.number);
        let old = self.versions().join(format!("{}.old", v.number));
        store::remove(&old)?;
        if dir.exists() {
            fs::rename(&dir, &old)?;
        }
        fs::rename(&tmp, &dir)?;
        store::sync(&self.versions())?;
        store::remove(&old)
    }

    /// Whether a version's folder still has the parts needed to start.
    pub fn intact(&self, v: &Version) -> bool {
        let dir = self.dir(v.number);
        let links = [
            ("systemd", &v.base.systemd),
            ("kernel", &v.base.kernel),
            ("kernel-modules", &v.base.modules),
            ("glibc", &v.base.glibc),
            ("tzdata", &v.base.tzdata),
            ("cacert", &v.base.cacert),
        ];
        let there = |p: &str| fs::symlink_metadata(dir.join(p)).is_ok();
        links
            .iter()
            .all(|(n, to)| fs::read_link(dir.join(n)).is_ok_and(|l| l == Path::new(to)))
            && [
                "sw/bin/bash",
                "sw/bin/login",
                "sw/share",
                "run/systemd/system/getty.target.wants",
            ]
            .iter()
            .all(|p| there(p))
            && fs::metadata(dir.join("bin/revive")).is_ok_and(|m| m.len() > 1 << 20)
    }

    fn at(&self, logical: &Path) -> PathBuf {
        self.root.join(logical.strip_prefix("/").unwrap_or(logical))
    }

    /// Follows links as if `root` were "/", so it also works on a mounted disk.
    pub fn real(&self, path: &Path) -> Option<PathBuf> {
        let mut todo: Vec<OsString> = parts(path);
        let mut out = PathBuf::from("/");
        let mut hops = 0;
        while let Some(c) = todo.pop() {
            if c == ".." {
                out.pop();
                continue;
            }
            let next = out.join(&c);
            let meta = fs::symlink_metadata(self.at(&next)).ok()?;
            if meta.is_symlink() {
                hops += 1;
                if hops > 40 {
                    return None;
                }
                let target = fs::read_link(self.at(&next)).ok()?;
                if target.is_absolute() {
                    out = PathBuf::from("/");
                }
                todo.extend(parts(&target));
            } else {
                out = next;
            }
        }
        Some(out)
    }

    /// Builds one folder of links out of many. Earlier folders win over later ones.
    /// A subfolder only one package has becomes a single link.
    fn merge(&self, from: &[PathBuf], to: &Path, skip: &[&str]) -> Result<()> {
        fs::create_dir_all(to)?;
        let mut names: BTreeMap<OsString, Vec<PathBuf>> = BTreeMap::new();
        for dir in from {
            let real = self.real(dir).context("a package folder vanished")?;
            for e in fs::read_dir(self.at(&real))? {
                let name = e?.file_name();
                if skip.iter().any(|s| name == *s) {
                    continue;
                }
                names.entry(name.clone()).or_default().push(real.join(name));
            }
        }
        for (name, mut found) in names {
            let to = to.join(&name);
            let is_dir = |p: &PathBuf| self.real(p).is_some_and(|r| self.at(&r).is_dir());
            if found.len() > 1 && is_dir(&found[0]) {
                found.retain(is_dir);
            }
            // Unit folders stay real folders, so our own additions can go inside.
            let open = [".wants", ".requires", ".d"]
                .iter()
                .any(|s| name.to_string_lossy().ends_with(s));
            if is_dir(&found[0]) && (found.len() > 1 || open) {
                self.merge(&found, &to, &[])?;
            } else {
                symlink(self.alias(&found[0]).unwrap_or(found[0].clone()), &to)?;
            }
        }
        Ok(())
    }

    /// Writes down which app opens which kind of file. Without this list, apps are not offered
    /// for the files they can open.
    fn index_types(&self, dir: &Path) -> Result<()> {
        // A link to the folder of a single package cannot be added to.
        if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
            return Ok(());
        }
        let mut types: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut files: Vec<PathBuf> = fs::read_dir(dir)?.flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e == "desktop"))
        {
            // Links lead to packages, which may be on a mounted drive during an installation.
            let file = match fs::read_link(f) {
                Ok(to) => self.real(&to).map(|r| self.at(&r)),
                Err(_) => Some(f.clone()),
            };
            let Some(text) = file.and_then(|f| fs::read_to_string(f).ok()) else {
                continue;
            };
            let name = f.file_name().unwrap_or_default().to_string_lossy();
            for kind in types_of(&text) {
                let apps = types.entry(kind.to_owned()).or_default();
                if !apps.iter().any(|a| *a == name) {
                    apps.push(name.clone().into_owned());
                }
            }
        }
        let mut out = "[MIME Cache]\n".to_owned();
        for (kind, apps) in types {
            out += &format!("{kind}={};\n", apps.join(";"));
        }
        let to = dir.join("mimeinfo.cache");
        // It may be a link to the list of one package.
        let _ = fs::remove_file(&to);
        fs::write(&to, out).context("writing the list of file types")
    }

    /// Services can have second names: links to another file in the same folder. They have
    /// to stay that way, or systemd takes them for two separate services.
    fn alias(&self, path: &Path) -> Option<PathBuf> {
        let unit = [".service", ".socket", ".target", ".timer", ".path"];
        let name = path.file_name()?.to_str()?;
        let to = fs::read_link(self.at(path)).ok()?;
        let other = to.file_name()?.to_str()?;
        (to.components().count() == 1 && other != name && unit.iter().any(|u| name.ends_with(u)))
            .then(|| to.clone())
    }

    /// Removes old versions but keeps the current one, the newest few and `also`.
    /// Returns the bytes freed in the store.
    pub fn clean(&self, store: &mut Store, also: &[u32]) -> Result<u64> {
        let current = self.current()?;
        let all = self.list()?;
        let recent: Vec<u32> = all.iter().rev().take(KEEP).map(|v| v.number).collect();
        // One version of the previous system too, so its boot file keeps working.
        let mut systems: Vec<u32> = all.iter().map(|v| v.system).collect();
        systems.dedup();
        systems.sort_unstable();
        systems.dedup();
        let last_systems: Vec<u32> = systems.iter().rev().take(2).copied().collect();
        let newest_of = |s: u32| all.iter().rev().find(|v| v.system == s).map(|v| v.number);
        let anchors: Vec<u32> = last_systems.iter().filter_map(|s| newest_of(*s)).collect();
        let (keep, drop): (Vec<&Version>, Vec<&Version>) = all.iter().partition(|v| {
            v.number == current.number
                || recent.contains(&v.number)
                || anchors.contains(&v.number)
                || also.contains(&v.number)
        });
        for v in &drop {
            store::remove(&self.dir(v.number))?;
        }
        for e in fs::read_dir(self.versions())? {
            let e = e?;
            if e.file_name().to_string_lossy().starts_with(".new-") {
                store::remove(&e.path())?;
            }
        }
        store::sync(&self.versions())?;
        let wanted = store.closure(keep.iter().flat_map(|v| v.paths()));
        let missing: Vec<&String> = wanted
            .iter()
            .filter(|n| fs::symlink_metadata(store.on_disk(n)).is_err())
            .collect();
        ensure!(
            missing.is_empty(),
            "{} packages are missing; run `revive check` before cleaning",
            missing.len()
        );
        let catalogs: Vec<u64> = keep.iter().map(|v| v.catalog).collect();
        crate::catalog::clean(&self.root, &catalogs)?;
        store.clean(&wanted)
    }
}

fn parts(path: &Path) -> Vec<OsString> {
    path.components()
        .rev()
        .filter_map(|c| match c {
            Component::Normal(n) => Some(n.to_owned()),
            Component::ParentDir => Some("..".into()),
            Component::RootDir | Component::CurDir | Component::Prefix(_) => None,
        })
        .collect()
}

/// Points a link somewhere else in one step.
pub fn relink(target: &Path, link: &Path) -> Result<()> {
    let name = link.file_name().context("link has no name")?;
    let tmp = link.with_file_name(format!(".{}.new", name.to_string_lossy()));
    store::remove(&tmp)?;
    symlink(target, &tmp)?;
    fs::rename(&tmp, link).with_context(|| format!("linking {}", link.display()))
}

/// The kinds of files an app opens, from its menu entry.
fn types_of(entry: &str) -> impl Iterator<Item = &str> {
    entry
        .lines()
        // Later parts describe extra actions.
        .take_while(|l| !l.starts_with("[Desktop Action"))
        .filter_map(|l| l.strip_prefix("MimeType="))
        .flat_map(|l| l.split(';'))
        .map(str::trim)
        .filter(|t| t.contains('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_types_of_an_app() {
        let t = "[Desktop Entry]\nName=X\nMimeType=audio/ogg;audio/flac;\n[Desktop Action a]\nMimeType=no/no;\n";
        assert_eq!(types_of(t).collect::<Vec<_>>(), ["audio/ogg", "audio/flac"]);
    }

    fn fake() -> (System, Base) {
        let root =
            std::env::temp_dir().join(format!("revive-ver-{:?}", std::thread::current().id()));
        store::remove(&root).unwrap();
        let s = root.join("nix/store");
        for (f, text) in [
            ("a/bin/tool", "a"),
            ("a/share/man/a.1", "a"),
            ("b/bin/tool", "b"),
            ("b/bin/other", "b"),
            ("b/share/man/b.1", "b"),
            ("b/share/only/x", "b"),
            ("sysd/example/systemd/system/x.service", "x"),
            ("sysd/example/systemd/system/t.target.wants/x.service", "x"),
        ] {
            fs::create_dir_all(s.join(f).parent().unwrap()).unwrap();
            fs::write(s.join(f), text).unwrap();
        }
        // An absolute link must resolve inside `root`, not on the host.
        fs::create_dir_all(s.join("c")).unwrap();
        symlink("/nix/store/b/bin", s.join("c/bin")).unwrap();
        let p = |n: &str| format!("/nix/store/{n}");
        let base = Base {
            systemd: p("sysd"),
            kernel: p("k"),
            modules: p("m"),
            glibc: p("g"),
            tzdata: p("t"),
            cacert: p("ca"),
            packages: vec![p("a"), p("c")],
            ..Base::default()
        };
        (System::new(root), base)
    }

    fn version(number: u32, base: &Base, apps: Vec<App>) -> Version {
        Version {
            number,
            system: 1,
            created: 0,
            reason: String::new(),
            catalog: 1,
            base: base.clone(),
            apps,
        }
    }

    #[test]
    fn builds_and_switches_versions() {
        let (sys, base) = fake();
        let tool = sys.root.join("tool");
        fs::write(&tool, "x").unwrap();
        sys.make(&version(1, &base, vec![]), &tool).unwrap();
        let app = App {
            name: "b".into(),
            version: "1".into(),
            paths: vec!["/nix/store/b".into()],
        };
        sys.make(&version(2, &base, vec![app]), &tool).unwrap();
        sys.set_current(2).unwrap();
        assert_eq!(sys.current().unwrap().number, 2);
        let link = |p: &str| fs::read_link(sys.dir(2).join(p)).unwrap();
        assert_eq!(link("sw/bin/tool"), Path::new("/nix/store/a/bin/tool"));
        assert_eq!(link("sw/bin/other"), Path::new("/nix/store/b/bin/other"));
        assert_eq!(link("sw/share/only"), Path::new("/nix/store/b/share/only"));
        assert!(sys.dir(2).join("sw/share/man/a.1").is_symlink());
        assert!(
            sys.dir(2)
                .join("run/systemd/system/t.target.wants/x.service")
                .is_symlink()
        );
        assert_eq!(sys.next_number().unwrap(), 3);
        // A damaged version is skipped instead of breaking everything.
        fs::write(sys.dir(2).join("version.json"), "{").unwrap();
        assert_eq!(sys.current().unwrap().number, 1);
        store::remove(&sys.root).unwrap();
    }
}
