//! A folder kept as one encrypted file on the repair stick, such as the login of Claude Code.
//! It is only ever unpacked into memory.

use anyhow::{Context, Result, bail, ensure};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::pbkdf2;
use ring::rand::{SecureRandom, SystemRandom};
use std::io::Write;
use std::num::NonZeroU32;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path};
use std::{fs, io};

const MARK: &[u8; 8] = b"RVAULT01";
const ROUNDS: u32 = 1_000_000;
const HEAD: usize = 8 + 4 + 16 + 12;
const LARGEST: u64 = 300 << 20;
/// Things the program makes again by itself.
const SKIP: [&str; 7] = [
    "home",
    "cache",
    "statsig",
    "debug",
    "downloads",
    "shell-snapshots",
    "telemetry",
];

pub struct Key {
    salt: [u8; 16],
    rounds: u32,
    key: LessSafeKey,
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    SystemRandom::new()
        .fill(&mut b)
        .map_err(|_| anyhow::anyhow!("no random numbers"))?;
    Ok(b)
}

impl Key {
    pub fn new(password: &str) -> Result<Self> {
        Self::from(password, random()?, ROUNDS)
    }

    fn from(password: &str, salt: [u8; 16], rounds: u32) -> Result<Self> {
        let mut k = [0u8; 32];
        let n = NonZeroU32::new(rounds).context("damaged file")?;
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            n,
            &salt,
            password.as_bytes(),
            &mut k,
        );
        let key = UnboundKey::new(&AES_256_GCM, &k).map_err(|_| anyhow::anyhow!("no key"))?;
        k.fill(0);
        Ok(Self {
            salt,
            rounds,
            key: LessSafeKey::new(key),
        })
    }
}

fn collect(dir: &Path, base: &Path, out: &mut Vec<u8>) -> Result<()> {
    for e in fs::read_dir(dir)?.flatten() {
        let (path, kind) = (e.path(), e.file_type()?);
        if kind.is_dir() {
            if dir != base || !SKIP.iter().any(|s| e.file_name() == *s) {
                collect(&path, base, out)?;
            }
        } else if kind.is_file() {
            // Files come and go while the program runs.
            let Ok(data) = fs::read(&path) else { continue };
            let name = path.strip_prefix(base)?.to_string_lossy().into_owned();
            out.extend((name.len() as u32).to_le_bytes());
            out.extend(name.as_bytes());
            out.extend((data.len() as u64).to_le_bytes());
            out.extend(data);
            ensure!(out.len() as u64 <= LARGEST, "more than 300 MB to keep");
        }
    }
    Ok(())
}

/// Writes the folder into the file. The old file stays until the new one is complete.
pub fn save(key: &Key, dir: &Path, file: &Path) -> Result<()> {
    let mut plain = Vec::new();
    collect(dir, dir, &mut plain)?;
    let mut data = zstd::encode_all(plain.as_slice(), 3)?;
    plain.fill(0);
    let nonce: [u8; 12] = random()?;
    let mut head = Vec::with_capacity(HEAD);
    head.extend(MARK);
    head.extend(key.rounds.to_le_bytes());
    head.extend(key.salt);
    head.extend(nonce);
    key.key
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(head.clone()),
            &mut data,
        )
        .map_err(|_| anyhow::anyhow!("encrypting failed"))?;
    let new = file.with_extension("new");
    let mut f = fs::File::create(&new).with_context(|| format!("writing {}", new.display()))?;
    f.write_all(&head)?;
    f.write_all(&data)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&new, file).context("writing to the stick")?;
    if let Some(d) = file.parent() {
        let _ = fs::File::open(d).and_then(|d| d.sync_all());
    }
    Ok(())
}

/// Unpacks the file into a folder. None: the password is wrong.
pub fn open(password: &str, file: &Path, dir: &Path) -> Result<Option<Key>> {
    let all = fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    ensure!(
        all.len() > HEAD && &all[..8] == MARK,
        "{} is damaged",
        file.display()
    );
    let (head, data) = all.split_at(HEAD);
    let rounds = u32::from_le_bytes(head[8..12].try_into()?);
    ensure!(rounds <= 20_000_000, "{} is damaged", file.display());
    let key = Key::from(password, head[12..28].try_into()?, rounds)?;
    let nonce = Nonce::try_assume_unique_for_key(&head[28..40])
        .map_err(|_| anyhow::anyhow!("damaged file"))?;
    let mut data = data.to_vec();
    let Ok(plain) = key.key.open_in_place(nonce, Aad::from(head), &mut data) else {
        return Ok(None);
    };
    let plain = zstd::decode_all(&*plain)?;
    let mut rest = plain.as_slice();
    let mut take = |n: usize| -> Result<&[u8]> {
        ensure!(n <= rest.len(), "damaged file");
        let (a, b) = rest.split_at(n);
        rest = b;
        Ok(a)
    };
    let mut left = plain.len();
    while left > 0 {
        let n = u32::from_le_bytes(take(4)?.try_into()?) as usize;
        let name = std::str::from_utf8(take(n)?)?.to_owned();
        let size = u64::from_le_bytes(take(8)?.try_into()?) as usize;
        let body = take(size)?;
        left -= 12 + n + size;
        let path = Path::new(&name);
        if !path.components().all(|c| matches!(c, Component::Normal(_))) {
            bail!("damaged file");
        }
        let to = dir.join(path);
        if let Some(p) = to.parent() {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(p)?;
        }
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&to)?;
        io::copy(&mut &*body, &mut f)?;
    }
    Ok(Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_folder_and_its_secret() {
        let base = std::env::temp_dir().join(format!("revive-vault-{}", std::process::id()));
        let (a, b, file) = (base.join("a"), base.join("b"), base.join("v"));
        fs::create_dir_all(a.join("projects/x")).unwrap();
        fs::create_dir_all(a.join("cache")).unwrap();
        fs::write(a.join(".credentials.json"), "secret-token").unwrap();
        fs::write(a.join("projects/x/1"), "").unwrap();
        fs::write(a.join("cache/big"), "again").unwrap();
        let key = Key::from("pass word", [7; 16], 1000).unwrap();
        save(&key, &a, &file).unwrap();
        save(&key, &a, &file).unwrap();
        let raw = fs::read(&file).unwrap();
        assert!(!raw.windows(6).any(|w| w == b"secret"));
        fs::create_dir_all(&b).unwrap();
        assert!(open("other", &file, &b).unwrap().is_none());
        assert!(open("pass word", &file, &b).unwrap().is_some());
        assert_eq!(
            fs::read(b.join(".credentials.json")).unwrap(),
            b"secret-token"
        );
        assert!(b.join("projects/x/1").exists() && !b.join("cache").exists());
        let mut bad = raw;
        let n = bad.len() - 20;
        bad[n] ^= 1;
        fs::write(&file, bad).unwrap();
        assert!(open("pass word", &file, &b).unwrap().is_none());
        fs::remove_dir_all(base).unwrap();
    }
}
