//! The list of every installable package, made and signed by us.
//!
//! A catalog is a zstd file: one JSON header line, then one JSON line per package,
//! sorted by name. `index.json` names the newest one and is signed.

use crate::store::{self, base64_decode, write_atomic};
use anyhow::{Context, Result, anyhow, bail, ensure};
use ring::{digest, signature};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};

/// Public half of the key that signs catalogs.
const KEY: &str = include_str!("../catalog-key.pub");

/// What every system is made of, besides the apps someone installs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Base {
    pub systemd: String,
    pub kernel: String,
    pub modules: String,
    pub firmware: String,
    pub glibc: String,
    pub tzdata: String,
    pub cacert: String,
    /// Packages whose programs, services and files make up the system.
    pub packages: Vec<String>,
}

impl Base {
    /// Firmware is left out: only the needed files are taken from it.
    pub fn paths(&self) -> Vec<String> {
        let mut v = vec![
            self.systemd.clone(),
            self.kernel.clone(),
            self.modules.clone(),
            self.glibc.clone(),
            self.tzdata.clone(),
            self.cacert.clone(),
        ];
        v.extend(self.packages.iter().cloned());
        v
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Header {
    /// Grows with every catalog, so an old one can never be passed off as new.
    pub id: u64,
    pub date: String,
    /// Where the matching Nixpkgs source is, for apps that must be assembled here.
    pub nixpkgs: String,
    pub base: Base,
    /// The newest build of this program, served next to the catalog.
    #[serde(default)]
    pub tool: Option<Tool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tool {
    pub file: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Package {
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "v", default)]
    pub version: String,
    #[serde(rename = "d", default)]
    pub about: String,
    #[serde(rename = "m", default)]
    pub program: Option<String>,
    #[serde(rename = "p")]
    pub paths: Vec<String>,
    /// Closed source: not prebuilt, has to be assembled on this PC.
    #[serde(rename = "l", default)]
    pub closed: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Index {
    pub id: u64,
    pub file: String,
    pub sha256: String,
}

pub struct Catalog {
    path: PathBuf,
    pub header: Header,
}

fn lines(path: &Path) -> Result<impl Iterator<Item = std::io::Result<String>> + use<>> {
    let f = File::open(path).with_context(|| format!("opening {}", path.display()))?;
    Ok(BufReader::with_capacity(1 << 17, zstd::Decoder::new(f)?).lines())
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn folder(root: &Path) -> PathBuf {
    root.join("nix/revive/catalogs")
}

pub fn file(root: &Path, id: u64) -> PathBuf {
    folder(root).join(format!("{id}.zst"))
}

impl Catalog {
    pub fn open(path: &Path) -> Result<Self> {
        let first = lines(path)?.next().context("the catalog is empty")??;
        Ok(Self {
            path: path.to_owned(),
            header: serde_json::from_str(&first).context("reading the catalog header")?,
        })
    }

    pub fn load(root: &Path, id: u64) -> Result<Self> {
        Self::open(&file(root, id))
    }

    /// The packages with these names, in the same order. `None` where there is none.
    pub fn look_up(&self, names: &[String]) -> Result<Vec<Option<Package>>> {
        let mut found: Vec<Option<Package>> = vec![None; names.len()];
        let keys: Vec<String> = names
            .iter()
            .map(|n| Ok(format!("{{\"n\":{},", serde_json::to_string(n)?)))
            .collect::<Result<_>>()?;
        for line in lines(&self.path)?.skip(1) {
            let line = line?;
            for i in (0..keys.len()).filter(|i| line.starts_with(&keys[*i])) {
                found[i] = Some(serde_json::from_str(&line)?);
            }
        }
        Ok(found)
    }

    pub fn find(&self, names: &[String]) -> Result<Vec<Package>> {
        let mut out = Vec::new();
        for (name, p) in names.iter().zip(self.look_up(names)?) {
            match p {
                Some(p) => out.push(p),
                None => {
                    let near: Vec<String> =
                        self.search(name, 5)?.into_iter().map(|p| p.name).collect();
                    if near.is_empty() {
                        bail!("no package is called {name}");
                    }
                    bail!(
                        "no package is called {name}. Close ones: {}",
                        near.join(", ")
                    );
                }
            }
        }
        Ok(out)
    }

    /// Best matches first: exact name, name starts with it, name has it, description has it.
    pub fn search(&self, text: &str, max: usize) -> Result<Vec<Package>> {
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        ensure!(!words.is_empty(), "nothing to search for");
        let mut hits: Vec<(usize, usize, Package)> = Vec::new();
        for line in lines(&self.path)?.skip(1) {
            let line = line?;
            let low = line.to_lowercase();
            if !words.iter().all(|w| low.contains(w.as_str())) {
                continue;
            }
            let p: Package = serde_json::from_str(&line)?;
            let name = p.name.to_lowercase();
            let about = p.about.to_lowercase();
            let w = &words[0];
            let program = p.program.as_deref() == Some(w.as_str());
            let rank = match () {
                () if name == *w => 0,
                () if program => 1,
                () if name.starts_with(w.as_str()) => 2,
                () if words.iter().all(|w| name.contains(w.as_str())) => 3,
                () if words
                    .iter()
                    .all(|w| name.contains(w.as_str()) || about.contains(w.as_str())) =>
                {
                    4
                }
                () => continue,
            };
            hits.push((rank, p.name.len(), p));
        }
        hits.sort_by(|a, b| (a.0, a.1, &a.2.name).cmp(&(b.0, b.1, &b.2.name)));
        hits.truncate(max);
        Ok(hits.into_iter().map(|h| h.2).collect())
    }
}

pub fn verify(data: &[u8], sig: &str) -> Result<()> {
    let key = base64_decode(KEY).context("bad built-in key")?;
    let sig = base64_decode(sig).context("the signature is not readable")?;
    signature::UnparsedPublicKey::new(&signature::ED25519, key)
        .verify(data, &sig)
        .map_err(|_| anyhow!("the catalog is not signed by ReviveOS"))
}

/// Copies a catalog file that is already trusted (from the ISO) into a system.
pub fn import(root: &Path, from: &Path) -> Result<Catalog> {
    let id = Catalog::open(from)?.header.id;
    let to = file(root, id);
    if !to.exists() {
        write_atomic(&to, &fs::read(from)?)?;
    }
    Catalog::open(&to)
}

fn get(server: &str, name: &str) -> Result<Vec<u8>> {
    ensure!(!name.contains('/'), "bad file name from the server");
    let url = format!("{}/{name}", server.trim_end_matches('/'));
    let agent = store::agent();
    store::retry(&format!("downloading {url}"), || {
        let mut r = agent.get(&url).call()?;
        ensure!(r.status().as_u16() == 200, "server says {}", r.status());
        let mut v = Vec::new();
        r.body_mut().as_reader().take(1 << 30).read_to_end(&mut v)?;
        Ok(v)
    })
}

/// Downloads the program that belongs to a catalog. The signed catalog holds its hash.
pub fn fetch_tool(server: &str, tool: &Tool, to: &Path) -> Result<()> {
    let data = get(server, &tool.file)?;
    let sum = digest::digest(&digest::SHA256, &data);
    ensure!(
        hex(sum.as_ref()) == tool.sha256,
        "the new Revive program is damaged"
    );
    write_atomic(to, &data)?;
    fs::set_permissions(to, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(())
}

/// Fetches the newest catalog if it is newer than `have`.
pub fn update(root: &Path, server: &str, have: u64) -> Result<Option<Catalog>> {
    let get = |name: &str| get(server, name);
    let index = get("index.json")?;
    verify(&index, &String::from_utf8_lossy(&get("index.json.sig")?))?;
    let index: Index = serde_json::from_slice(&index)?;
    if index.id <= have {
        return Ok(None);
    }
    let data = get(&index.file)?;
    let sum = digest::digest(&digest::SHA256, &data);
    ensure!(hex(sum.as_ref()) == index.sha256, "the catalog is damaged");
    let to = file(root, index.id);
    write_atomic(&to, &data)?;
    let c = Catalog::open(&to)?;
    ensure!(
        c.header.id == index.id,
        "the catalog does not match its index"
    );
    Ok(Some(c))
}

/// Deletes catalogs no kept version uses.
pub fn clean(root: &Path, keep: &[u64]) -> Result<()> {
    for e in fs::read_dir(folder(root))? {
        let e = e?;
        let name = e.file_name().to_string_lossy().into_owned();
        let id = name.strip_suffix(".zst").and_then(|n| n.parse().ok());
        if id.is_some_and(|id| !keep.contains(&id)) {
            fs::remove_file(e.path())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("revive-cat-{:?}", std::thread::current().id()));
        let head = Header {
            id: 7,
            date: "2026-12-29".into(),
            nixpkgs: String::new(),
            base: Base::default(),
            tool: None,
        };
        let mut text = serde_json::to_string(&head).unwrap() + "\n";
        for (n, d) in [
            ("firefox", "Web browser"),
            ("firefoxpwa", "Web apps"),
            ("links2", "Small web browser"),
        ] {
            text += &format!(
                "{{\"n\":\"{n}\",\"v\":\"1\",\"d\":\"{d}\",\"m\":null,\"p\":[\"/nix/store/x\"],\"l\":false}}\n"
            );
        }
        fs::write(&path, zstd::encode_all(text.as_bytes(), 3).unwrap()).unwrap();
        path
    }

    #[test]
    fn finds_exact_names_and_suggests_near_ones() {
        let c = Catalog::open(&sample()).unwrap();
        assert_eq!(c.header.id, 7);
        assert_eq!(c.find(&["firefox".into()]).unwrap()[0].name, "firefox");
        let e = c.find(&["firefo".into()]).unwrap_err().to_string();
        assert!(e.contains("firefox"), "{e}");
    }

    #[test]
    fn search_ranks_names_over_descriptions() {
        let c = Catalog::open(&sample()).unwrap();
        let names: Vec<_> = c
            .search("web browser", 9)
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["links2", "firefox"]);
        assert_eq!(c.search("firefox", 1).unwrap()[0].name, "firefox");
    }

    #[test]
    fn unsigned_index_is_refused() {
        assert!(verify(b"{}", "AAAA").is_err());
    }
}
