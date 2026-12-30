//! Downloads prebuilt packages into /nix/store and remembers which ones are complete.

use crate::nar;
use crate::ui::Progress;
use anyhow::{Context, Result, anyhow, bail, ensure};
use ring::{digest, signature};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const CACHE: &str = "https://cache.nixos.org";
const CACHE_KEY_NAME: &str = "cache.nixos.org-1";
const CACHE_KEY: &str = "6NCHdD59X431o0gWypbMrAURkbJ16ZPMQFGspcDShjY=";
const DOWNLOADS: usize = 6;
const LOOKUPS: usize = 24;
const TRIES: u32 = 4;

/// One finished package on disk. `refs` are the names of the packages it needs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub hash: String,
    pub size: u64,
    pub refs: Vec<String>,
}

#[derive(Clone, Debug)]
struct Remote {
    entry: Entry,
    url: String,
    compression: String,
    file_size: u64,
}

pub struct Store {
    root: PathBuf,
    known: HashMap<String, Entry>,
    agent: ureq::Agent,
    mirror: Option<String>,
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .user_agent("revive-pkg")
        .build()
        .into()
}

/// "/nix/store/abc-name/bin/x" and "abc-name" both become "abc-name".
pub fn base_name(path: &str) -> &str {
    let rest = path.strip_prefix("/nix/store/").unwrap_or(path);
    rest.split('/').next().unwrap_or(rest)
}

pub fn valid_name(name: &str) -> bool {
    name.len() > 33
        && name.as_bytes()[32] == b'-'
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"+-._?=".contains(&c))
}

/// Nix's own base32: different alphabet, least significant digit last.
pub fn base32(bytes: &[u8]) -> String {
    const CHARS: &[u8] = b"0123456789abcdfghijklmnpqrsvwxyz";
    let len = (bytes.len() * 8).div_ceil(5);
    (0..len)
        .rev()
        .map(|n| {
            let (i, j) = (n * 5 / 8, n * 5 % 8);
            let hi = bytes.get(i + 1).map_or(0, |b| u16::from(*b) << (8 - j));
            let c = (u16::from(bytes[i]) >> j) | hi;
            char::from(CHARS[usize::from(c & 31)])
        })
        .collect()
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.trim().trim_end_matches('=').bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        acc = acc << 6 | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

struct HashWriter(digest::Context, u64);

impl Write for HashWriter {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.update(b);
        self.1 += b.len() as u64;
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct HashReader<R>(R, HashWriter);

impl<R: Read> Read for HashReader<R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.write_all(&b[..n])?;
        Ok(n)
    }
}

struct CountReader<'a, R>(R, &'a Progress, u64);

impl<R: Read> Read for CountReader<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(b)?;
        self.1.add(n as u64);
        self.2 += n as u64;
        Ok(n)
    }
}

fn hasher() -> HashWriter {
    HashWriter(digest::Context::new(&digest::SHA256), 0)
}

fn parse_narinfo(text: &str, want: &str) -> Result<Remote> {
    let mut f: HashMap<&str, &str> = HashMap::new();
    let mut sigs = Vec::new();
    for (k, v) in text.lines().filter_map(|l| l.split_once(": ")) {
        if k == "Sig" {
            sigs.push(v);
        } else {
            f.insert(k, v);
        }
    }
    let get = |k: &str| f.get(k).copied().ok_or_else(|| anyhow!("missing {k}"));
    let path = get("StorePath")?;
    let name = base_name(path);
    ensure!(name == want && valid_name(name), "wrong package returned");
    let refs: Vec<String> = f
        .get("References")
        .unwrap_or(&"")
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    ensure!(refs.iter().all(|r| valid_name(r)), "bad dependency name");
    let size: u64 = get("NarSize")?.parse()?;
    let hash = get("NarHash")?;
    let full: Vec<String> = refs.iter().map(|r| format!("/nix/store/{r}")).collect();
    let signed = format!("1;{path};{hash};{size};{}", full.join(","));
    let key = base64_decode(CACHE_KEY).context("bad built-in key")?;
    let key = signature::UnparsedPublicKey::new(&signature::ED25519, key);
    let ok = sigs
        .iter()
        .filter_map(|s| s.split_once(':'))
        .filter(|(n, _)| *n == CACHE_KEY_NAME)
        .filter_map(|(_, s)| base64_decode(s))
        .any(|s| key.verify(signed.as_bytes(), &s).is_ok());
    ensure!(ok, "signature is missing or wrong");
    Ok(Remote {
        entry: Entry {
            name: name.to_owned(),
            hash: hash.to_owned(),
            size,
            refs,
        },
        url: get("URL")?.to_owned(),
        compression: get("Compression")?.to_owned(),
        file_size: f.get("FileSize").and_then(|s| s.parse().ok()).unwrap_or(0),
    })
}

/// Runs `job` over `items` on a few threads and stops at the first error.
pub fn parallel<T: Sync, R: Send>(
    threads: usize,
    items: &[T],
    job: impl Fn(&T) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new((Vec::new(), None));
    std::thread::scope(|s| {
        for _ in 0..threads.min(items.len()) {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let r = job(item);
                    let mut done = done.lock().unwrap_or_else(|e| e.into_inner());
                    match r {
                        Ok(v) => done.0.push(v),
                        Err(e) => {
                            done.1.get_or_insert(e);
                            next.store(items.len(), Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    let (out, err) = done.into_inner().unwrap_or_else(|e| e.into_inner());
    err.map_or(Ok(out), Err)
}

pub fn retry<T>(what: &str, mut job: impl FnMut() -> Result<T>) -> Result<T> {
    let mut wait = 1;
    for _ in 1..TRIES {
        match job() {
            Ok(v) => return Ok(v),
            Err(_) => std::thread::sleep(Duration::from_secs(wait)),
        }
        wait *= 3;
    }
    job().with_context(|| what.to_owned())
}

impl Store {
    /// Opens the store of the system mounted at `root` ("/" for the running one).
    pub fn open(root: &Path) -> Result<Self> {
        let mut store = Self {
            root: root.to_owned(),
            known: HashMap::new(),
            agent: agent(),
            mirror: crate::config::get(Path::new("/"), "mirror"),
        };
        match File::open(store.registry()) {
            Ok(f) => {
                for line in BufReader::new(f).lines() {
                    // A crash can cut the last line short: that package is fetched again.
                    if let Ok(e) = serde_json::from_str::<Entry>(&line?) {
                        store.known.insert(e.name.clone(), e);
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("reading the package registry"),
        }
        Ok(store)
    }

    fn registry(&self) -> PathBuf {
        self.root.join("nix/revive/registry.jsonl")
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn on_disk(&self, name: &str) -> PathBuf {
        self.root.join("nix/store").join(base_name(name))
    }

    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.known.values()
    }

    fn has(&self, name: &str) -> bool {
        self.known.contains_key(name) && fs::symlink_metadata(self.on_disk(name)).is_ok()
    }

    /// Looks on the drive of an offline ISO first, then asks the mirror from revive.conf, if
    /// there is one. Signatures are checked either way, so neither can slip in anything.
    fn ask(&self, file: &str) -> Result<Box<dyn Read + Send>> {
        if let Some(f) = crate::packed::file(file) {
            return Ok(Box::new(f));
        }
        if let Some(m) = &self.mirror
            && let Ok(r) = self.agent.get(format!("{m}/{file}")).call()
            && r.status().as_u16() == 200
        {
            return Ok(Box::new(r.into_body().into_reader()));
        }
        let r = self.agent.get(format!("{CACHE}/{file}")).call()?;
        ensure!(r.status().as_u16() == 200, "server says {}", r.status());
        Ok(Box::new(r.into_body().into_reader()))
    }

    fn lookup(&self, name: &str) -> Result<Remote> {
        retry(&format!("looking up {name}"), || {
            let mut text = String::new();
            self.ask(&format!("{}.narinfo", &name[..32]))?
                .take(1 << 20)
                .read_to_string(&mut text)?;
            parse_narinfo(&text, name)
        })
    }

    /// Everything still to download so that `wanted` and all they need are present.
    fn missing(&self, wanted: &[String]) -> Result<Vec<Remote>> {
        let mut seen: HashSet<String> = HashSet::new();
        let mut level: Vec<String> = wanted.iter().map(|p| base_name(p).to_owned()).collect();
        let mut out = Vec::new();
        while !level.is_empty() {
            level.retain(|n| seen.insert(n.clone()));
            let (have, need): (Vec<_>, Vec<_>) = level.drain(..).partition(|n| self.has(n));
            if let Some(bad) = need.iter().find(|n| !valid_name(n)) {
                bail!("{bad} is not a package name");
            }
            for n in have {
                level.extend(self.known[&n].refs.iter().cloned());
            }
            for r in parallel(LOOKUPS, &need, |n| self.lookup(n))? {
                level.extend(r.entry.refs.iter().cloned());
                out.push(r);
            }
        }
        Ok(out)
    }

    /// Bytes to download and bytes added on disk.
    pub fn cost(&self, wanted: &[String]) -> Result<(u64, u64)> {
        let m = self.missing(wanted)?;
        let sum = |f: fn(&Remote) -> u64| m.iter().map(f).sum();
        Ok((sum(|r| r.file_size), sum(|r| r.entry.size)))
    }

    pub fn fetch(&mut self, wanted: &[String]) -> Result<()> {
        let mut todo = self.missing(wanted)?;
        if todo.is_empty() {
            return Ok(());
        }
        todo.sort_by_key(|r| std::cmp::Reverse(r.file_size));
        let total = todo.iter().map(|r| r.file_size).sum();
        let disk: u64 = todo.iter().map(|r| r.entry.size).sum();
        fs::create_dir_all(self.root.join("nix/store"))?;
        fs::create_dir_all(self.root.join("nix/revive"))?;
        let free = free_space(&self.root.join("nix"))?;
        // Files are compressed on disk, so a full-size estimate is on the safe side.
        ensure!(
            free > disk / 2 + (200 << 20),
            "not enough disk space: {} free, up to {} needed",
            crate::ui::size(free),
            crate::ui::size(disk)
        );
        let bar = Progress::new(&format!("Downloading {} packages", todo.len()), total);
        parallel(DOWNLOADS, &todo, |r| {
            retry(&format!("downloading {}", r.entry.name), || {
                self.download(r, &bar)
            })
        })?;
        bar.finish();
        // Files first, then the list that vouches for them, so a crash never lies.
        sync(&self.root.join("nix"))?;
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.registry())?;
        let mut lines = String::from("\n");
        for r in &todo {
            lines.push_str(&serde_json::to_string(&r.entry)?);
            lines.push('\n');
        }
        f.write_all(lines.as_bytes())?;
        f.sync_all()?;
        for r in todo {
            self.known.insert(r.entry.name.clone(), r.entry);
        }
        Ok(())
    }

    fn download(&self, r: &Remote, bar: &Progress) -> Result<()> {
        let name = &r.entry.name;
        let tmp = self.root.join("nix/store").join(format!(".new-{name}"));
        remove(&tmp)?;
        let mut counted = CountReader(self.ask(&r.url)?, bar, 0);
        let result = (|| {
            let body: Box<dyn Read + '_> = match r.compression.as_str() {
                "zstd" => Box::new(zstd::Decoder::new(&mut counted)?),
                "xz" => Box::new(liblzma::read::XzDecoder::new(&mut counted)),
                "none" => Box::new(&mut counted),
                other => bail!("unknown compression {other}"),
            };
            let mut body = HashReader(BufReader::with_capacity(1 << 16, body), hasher());
            nar::unpack(&mut body, &tmp)?;
            ensure!(
                io::copy(&mut body, &mut io::sink())? == 0,
                "extra data in archive"
            );
            let HashWriter(ctx, size) = body.1;
            let got = format!("sha256:{}", base32(ctx.finish().as_ref()));
            ensure!(
                got == r.entry.hash && size == r.entry.size,
                "damaged download"
            );
            Ok(())
        })();
        if let Err(e) = result {
            bar.sub(counted.2);
            let _ = remove(&tmp);
            return Err(e);
        }
        let dest = self.on_disk(name);
        remove(&dest)?;
        fs::rename(&tmp, &dest)?;
        Ok(())
    }

    /// Names of every package reachable from `wanted`.
    pub fn closure(&self, wanted: impl IntoIterator<Item = String>) -> HashSet<String> {
        let mut out = HashSet::new();
        let mut stack: Vec<String> = wanted
            .into_iter()
            .map(|p| base_name(&p).to_owned())
            .collect();
        while let Some(n) = stack.pop() {
            if out.contains(&n) {
                continue;
            }
            if let Some(e) = self.known.get(&n) {
                stack.extend(e.refs.iter().cloned());
            }
            out.insert(n);
        }
        out
    }

    /// Packages whose files no longer match what was downloaded.
    pub fn damaged(&self, names: &HashSet<String>) -> Result<Vec<String>> {
        let entries: Vec<&Entry> = names.iter().filter_map(|n| self.known.get(n)).collect();
        let bar = Progress::new("Checking packages", entries.iter().map(|e| e.size).sum());
        let bad = parallel(2, &entries, |e| {
            let mut h = hasher();
            let ok = nar::pack(&self.on_disk(&e.name), &mut h).is_ok()
                && format!("sha256:{}", base32(h.0.finish().as_ref())) == e.hash;
            bar.add(e.size);
            Ok((!ok).then(|| e.name.clone()))
        })?;
        bar.finish();
        let unknown = names.iter().filter(|n| !self.known.contains_key(*n));
        Ok(bad.into_iter().flatten().chain(unknown.cloned()).collect())
    }

    /// Forgets packages so the next `fetch` downloads them again.
    pub fn forget(&mut self, names: &[String]) -> Result<()> {
        for n in names {
            self.known.remove(n);
        }
        self.rewrite()
    }

    /// Adds packages that were built here instead of downloaded.
    pub fn adopt(&mut self, entries: Vec<Entry>) -> Result<()> {
        sync(&self.root.join("nix"))?;
        for e in entries {
            self.known.entry(e.name.clone()).or_insert(e);
        }
        self.rewrite()
    }

    /// Deletes every package that `keep` does not need. Returns the bytes freed.
    pub fn clean(&mut self, keep: &HashSet<String>) -> Result<u64> {
        let gone: Vec<Entry> = self
            .known
            .values()
            .filter(|e| !keep.contains(&e.name))
            .cloned()
            .collect();
        // Forget first: a crash then leaves unused files, never missing ones.
        self.known.retain(|n, _| keep.contains(n));
        self.rewrite()?;
        for e in fs::read_dir(self.root.join("nix/store"))? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if !keep.contains(&name) && name != ".links" {
                remove(&e.path())?;
            }
        }
        Ok(gone.iter().map(|e| e.size).sum())
    }

    fn rewrite(&self) -> Result<()> {
        let sorted: BTreeMap<_, _> = self.known.iter().collect();
        let mut text = String::new();
        for e in sorted.values() {
            text.push_str(&serde_json::to_string(e)?);
            text.push('\n');
        }
        write_atomic(&self.registry(), text.as_bytes())
    }
}

/// Deletes a file or folder, including read-only package folders. Missing is fine.
pub fn remove(path: &Path) -> Result<()> {
    fn go(path: &Path) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let meta = fs::symlink_metadata(path)?;
        if !meta.is_dir() {
            return fs::remove_file(path);
        }
        if meta.permissions().mode() & 0o700 != 0o700 {
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))?;
        }
        for e in fs::read_dir(path)? {
            go(&e?.path())?;
        }
        fs::remove_dir(path)
    }
    match go(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        r => r.with_context(|| format!("deleting {}", path.display())),
    }
}

/// Replaces a file so that a crash leaves either the old or the new one, complete.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().context("file has no folder")?;
    fs::create_dir_all(dir)?;
    let name = path.file_name().context("file has no name")?;
    let tmp = dir.join(format!(".{}.new", name.to_string_lossy()));
    let mut f = File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    fs::rename(&tmp, path)?;
    File::open(dir)?.sync_all()?;
    Ok(())
}

/// Flushes the whole filesystem that holds `path`.
pub fn sync(path: &Path) -> Result<()> {
    let f = File::open(path)?;
    // SAFETY: the descriptor is open for the whole call.
    let rc = unsafe { libc::syncfs(f.as_raw_fd()) };
    ensure!(rc == 0, "flushing to disk: {}", io::Error::last_os_error());
    Ok(())
}

pub fn free_space(path: &Path) -> Result<u64> {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes())?;
    // SAFETY: statvfs is plain data and `c` is a valid C string.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: as above, and `st` outlives the call.
    let rc = unsafe { libc::statvfs(c.as_ptr(), &mut st) };
    ensure!(
        rc == 0,
        "{}: {}",
        path.display(),
        io::Error::last_os_error()
    );
    Ok(st.f_bavail * st.f_frsize)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A real record from cache.nixos.org style data, signed by the real key, is
    // covered by the `live` test. These check the pure parts.
    #[test]
    fn base32_matches_nix() {
        // nix hash of the empty string
        let d = digest::digest(&digest::SHA256, b"");
        assert_eq!(
            base32(d.as_ref()),
            "0mdqa9w1p6cmli6976v4wi0sw9r4p5prkj7lzfd1877wk11c9c73"
        );
    }

    #[test]
    fn base64_works() {
        assert_eq!(base64_decode("aGVsbG8=").unwrap(), b"hello");
        assert!(base64_decode("a b").is_none());
    }

    #[test]
    fn unsigned_packages_are_refused() {
        let name = "0123456789abcdfghijklmnpqrsvwxyz-x";
        let text = format!(
            "StorePath: /nix/store/{name}\nURL: nar/x\nCompression: zstd\nNarHash: sha256:x\nNarSize: 1\nReferences: \n"
        );
        let err = parse_narinfo(&text, name).unwrap_err();
        assert!(err.to_string().contains("signature"));
    }

    #[test]
    #[ignore = "needs the internet"]
    fn live_signature_and_download() {
        let root = std::env::temp_dir().join(format!("revive-store-{}", std::process::id()));
        let name = std::env::var("REVIVE_TEST_PATH").unwrap();
        let mut s = Store::open(&root).unwrap();
        s.fetch(std::slice::from_ref(&name)).unwrap();
        let all = s.closure([name]);
        assert!(s.damaged(&all).unwrap().is_empty());
        remove(&root).unwrap();
    }
}
