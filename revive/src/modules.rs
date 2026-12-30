//! Finds and loads drivers for the hardware that is present.

use crate::sys;
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Modules {
    dir: PathBuf,
    deps: HashMap<String, (String, Vec<String>)>,
    aliases: Vec<(String, String)>,
    soft: HashMap<String, Vec<String>>,
    pub loaded: HashSet<String>,
}

/// "kernel/fs/btrfs/btrfs.ko.xz" becomes "btrfs". Dashes and underscores are equal.
pub fn module_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.split(".ko").next().unwrap_or(file).replace('-', "_")
}

/// Shell-style matching with `*`, `?` and `[...]`.
pub fn matches(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while t < text.len() {
        let step = match pattern.get(p) {
            Some(b'*') => {
                star = Some((p, t));
                p += 1;
                continue;
            }
            Some(b'?') => Some(1),
            Some(b'[') => pattern[p..]
                .iter()
                .position(|&c| c == b']')
                .and_then(|end| {
                    let set = &pattern[p + 1..p + end];
                    let mut i = 0;
                    let mut hit = false;
                    while i < set.len() {
                        if i + 2 < set.len() && set[i + 1] == b'-' {
                            hit |= (set[i]..=set[i + 2]).contains(&text[t]);
                            i += 3;
                        } else {
                            hit |= set[i] == text[t];
                            i += 1;
                        }
                    }
                    hit.then_some(end + 1)
                }),
            Some(&c) => (c == text[t]).then_some(1),
            None => None,
        };
        match (step, star) {
            (Some(n), _) => {
                p += n;
                t += 1;
            }
            (None, Some((sp, st))) => {
                p = sp + 1;
                t = st + 1;
                star = Some((sp, st + 1));
            }
            (None, None) => return false,
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

pub fn read_module(path: &Path) -> Result<Vec<u8>> {
    let raw = fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if path.extension().is_some_and(|e| e == "xz") {
        let mut out = Vec::new();
        liblzma::read::XzDecoder::new(raw.as_slice()).read_to_end(&mut out)?;
        return Ok(out);
    }
    Ok(raw)
}

/// Firmware files a driver says it may ask for.
pub fn firmware_of(module: &[u8]) -> Vec<String> {
    let key = b"\0firmware=";
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(at) = module[i..].windows(key.len()).position(|w| w == key) {
        let start = i + at + key.len();
        let end = start + module[start..].iter().position(|&c| c == 0).unwrap_or(0);
        out.push(String::from_utf8_lossy(&module[start..end]).into_owned());
        i = end;
    }
    out
}

/// All firmware a driver may want, including files some drivers forget to mention.
pub fn firmware_for(name: &str, module: &[u8]) -> Vec<String> {
    let mut v = firmware_of(module);
    let extra: &[&str] = match name {
        "ath11k" | "ath11k_pci" => &[
            "ath11k/WCN6855/hw2.0/*",
            "ath11k/WCN6855/hw2.1/*",
            "ath11k/QCA6390/hw2.0/*",
        ],
        "ath12k" => &["ath12k/WCN7850/hw2.0/*"],
        _ => &[],
    };
    v.extend(extra.iter().map(|s| (*s).to_owned()));
    v
}

impl Modules {
    /// `dir` is the folder with modules.dep in it.
    pub fn open(dir: &Path) -> Result<Self> {
        let read = |f: &str| fs::read_to_string(dir.join(f));
        let mut deps = HashMap::new();
        for line in read("modules.dep")
            .context("reading the driver list")?
            .lines()
        {
            let Some((file, needs)) = line.split_once(':') else {
                continue;
            };
            let needs = needs.split_whitespace().map(str::to_owned).collect();
            deps.insert(module_name(file), (file.to_owned(), needs));
        }
        let mut aliases = Vec::new();
        for line in read("modules.alias").unwrap_or_default().lines() {
            let mut w = line.split_whitespace();
            if let (Some("alias"), Some(p), Some(m)) = (w.next(), w.next(), w.next()) {
                aliases.push((p.to_owned(), m.to_owned()));
            }
        }
        let mut soft = HashMap::new();
        for line in read("modules.softdep").unwrap_or_default().lines() {
            let mut w = line.split_whitespace();
            if let (Some("softdep"), Some(m)) = (w.next(), w.next()) {
                let needs: Vec<String> =
                    w.filter(|w| !w.ends_with(':')).map(str::to_owned).collect();
                // A driver can have several of these lines.
                soft.entry(m.replace('-', "_"))
                    .or_insert_with(Vec::new)
                    .extend(needs);
            }
        }
        Ok(Self {
            dir: dir.to_owned(),
            deps,
            aliases,
            soft,
            loaded: HashSet::new(),
        })
    }

    /// The driver folder for the running kernel under `root`.
    pub fn for_running_kernel(root: &Path) -> Result<Self> {
        let release = fs::read_to_string("/proc/sys/kernel/osrelease")?;
        Self::open(&root.join("lib/modules").join(release.trim()))
    }

    pub fn path_of(&self, name: &str) -> Option<PathBuf> {
        Some(self.dir.join(&self.deps.get(&name.replace('-', "_"))?.0))
    }

    /// Drivers whose hardware list includes this device or feature name.
    pub fn for_alias(&self, alias: &str) -> Vec<String> {
        let a = alias.as_bytes();
        let mut out: Vec<String> = self
            .aliases
            .iter()
            .filter(|(p, _)| {
                let p = p.as_bytes();
                (p.first() == a.first() || p.first() == Some(&b'*')) && matches(p, a)
            })
            .map(|(_, m)| m.clone())
            .collect();
        out.dedup();
        out
    }

    pub fn names(&self) -> impl Iterator<Item = (&String, &str)> {
        self.deps.iter().map(|(n, (f, _))| (n, f.as_str()))
    }

    /// Every driver needed to use `name`, itself included.
    pub fn with_needs(&self, name: &str) -> HashSet<String> {
        let mut out = HashSet::new();
        let mut stack = vec![name.to_owned()];
        while let Some(raw) = stack.pop() {
            let n = raw.replace('-', "_");
            let Some((_, needs)) = self.deps.get(&n) else {
                // Soft needs can name a feature: crc32c stands for crypto-crc32c.
                let feature = raw.strip_prefix("crypto-").unwrap_or(&raw);
                let found = self.for_alias(&format!("crypto-{feature}"));
                stack.extend(found.into_iter().filter(|m| !out.contains(m)));
                continue;
            };
            if out.insert(n.clone()) {
                stack.extend(needs.iter().map(|f| module_name(f)));
                stack.extend(self.soft.get(&n).into_iter().flatten().cloned());
            }
        }
        out
    }

    /// Loads a driver by name or alias with everything it needs.
    pub fn load(&mut self, name: &str, options: &str) -> Result<()> {
        let key = name.replace('-', "_");
        if self.loaded.contains(&key) {
            return Ok(());
        }
        let Some((file, needs)) = self.deps.get(&key).cloned() else {
            for m in self.for_alias(name) {
                if self.deps.contains_key(&m.replace('-', "_")) {
                    self.load(&m, options)?;
                }
            }
            return Ok(());
        };
        self.loaded.insert(key.clone());
        for s in self.soft.get(&key).cloned().unwrap_or_default() {
            // Soft needs are optional by definition.
            let _ = self.load(&s, "");
        }
        for n in needs.iter().rev() {
            self.load(&module_name(n), "")?;
        }
        let data = read_module(&self.dir.join(&file))?;
        sys::load_module(&data, options).with_context(|| format!("loading {name}"))
    }

    pub fn load_for(&mut self, alias: &str) {
        for m in self.for_alias(alias) {
            // One driver refusing the hardware must not stop the others.
            let _ = self.load(&m, "");
        }
    }

    /// Loads drivers for everything plugged in right now. Returns how many were new.
    pub fn coldplug(&mut self) -> usize {
        let before = self.loaded.len();
        for a in present() {
            self.load_for(&a);
        }
        self.loaded.len() - before
    }
}

/// Hardware names of all devices the kernel sees.
pub fn present() -> HashSet<String> {
    fn walk(dir: &Path, out: &mut HashSet<String>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                walk(&e.path(), out);
            } else if e.file_name() == "modalias"
                && let Ok(t) = fs::read_to_string(e.path())
                && !t.trim().is_empty()
            {
                out.insert(t.trim().to_owned());
            }
        }
    }
    let mut out = HashSet::new();
    walk(Path::new("/sys/devices"), &mut out);
    out
}

/// Keeps loading drivers for devices plugged in later. Never returns normally.
pub fn hotplug(root: &Path) -> Result<()> {
    let mut m = Modules::for_running_kernel(root)?;
    let mut socket = sys::uevents()?;
    m.coldplug();
    let mut buf = vec![0; 16384];
    loop {
        let n = match socket.read(&mut buf) {
            Ok(n) => n,
            // Too many events at once: look at everything again.
            Err(_) => {
                m.coldplug();
                continue;
            }
        };
        for part in buf[..n].split(|&b| b == 0) {
            if let Some(a) = part.strip_prefix(b"MODALIAS=") {
                m.load_for(&String::from_utf8_lossy(a));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_patterns() {
        let m = |p: &str, t: &str| matches(p.as_bytes(), t.as_bytes());
        assert!(m("pci:v00008086d*sv*", "pci:v00008086d00005912sv0000"));
        assert!(m("usb:v1d6Bp000[23]d*", "usb:v1d6Bp0003d0602"));
        assert!(m("a[0-9a-c]z", "abz"));
        assert!(!m("a[0-9]z", "abz"));
        assert!(!m("pci:v00008086*", "pci:v000010DE"));
        assert!(m("*", ""));
        assert!(!m("a*b", "a"));
    }

    #[test]
    fn names_and_firmware() {
        assert_eq!(module_name("kernel/crypto/aes-ni.ko.xz"), "aes_ni");
        let blob = b"x\0firmware=a/b.bin\0firmware=c.fw\0license=GPL\0";
        assert_eq!(firmware_of(blob), ["a/b.bin", "c.fw"]);
    }

    #[test]
    fn soft_needs_are_followed() {
        let d = std::env::temp_dir().join(format!("revive-soft-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("modules.dep"), "fs/btrfs.ko.xz: lib/raid6.ko.xz\nlib/raid6.ko.xz:\ncrypto/crc32c-cryptoapi.ko.xz:\ncrypto/xxhash_generic.ko.xz:\n").unwrap();
        fs::write(
            d.join("modules.alias"),
            "alias crypto-crc32c crc32c_cryptoapi\nalias crypto-xxhash64 xxhash_generic\n",
        )
        .unwrap();
        fs::write(
            d.join("modules.softdep"),
            "softdep btrfs pre: xxhash64\nsoftdep btrfs pre: crc32c\nsoftdep btrfs pre: sha256\n",
        )
        .unwrap();
        let mut got: Vec<_> = Modules::open(&d)
            .unwrap()
            .with_needs("btrfs")
            .into_iter()
            .collect();
        got.sort();
        assert_eq!(
            got,
            ["btrfs", "crc32c_cryptoapi", "raid6", "xxhash_generic"]
        );
        fs::remove_dir_all(&d).unwrap();
    }
}
