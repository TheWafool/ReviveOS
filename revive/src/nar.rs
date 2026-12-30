//! Reading, writing and hashing NAR archives, the format Nixpkgs builds ship in.

use anyhow::{Context, Result, bail, ensure};
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

const MAGIC: &[u8] = b"nix-archive-1";

fn read_len(r: &mut impl Read) -> Result<u64> {
    let mut b = [0; 8];
    r.read_exact(&mut b).context("archive ended early")?;
    Ok(u64::from_le_bytes(b))
}

fn skip_padding(r: &mut impl Read, len: u64) -> Result<()> {
    let pad = (8 - len % 8) % 8;
    let mut b = [0; 8];
    r.read_exact(&mut b[..pad as usize])?;
    ensure!(b == [0; 8], "bad padding in archive");
    Ok(())
}

fn token(r: &mut impl Read) -> Result<Vec<u8>> {
    let len = read_len(r)?;
    ensure!(len <= 4096, "archive token too long");
    let mut b = vec![0; len as usize];
    r.read_exact(&mut b)?;
    skip_padding(r, len)?;
    Ok(b)
}

fn expect(r: &mut impl Read, want: &[u8]) -> Result<()> {
    let got = token(r)?;
    ensure!(
        got == want,
        "expected {:?} in archive, found {:?}",
        String::from_utf8_lossy(want),
        String::from_utf8_lossy(&got)
    );
    Ok(())
}

/// Nixpkgs builds assume every file dates from one second after 1970.
fn freeze(path: &Path, mode: Option<u32>) -> Result<()> {
    if let Some(mode) = mode {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    }
    let c = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    let t = libc::timespec {
        tv_sec: 1,
        tv_nsec: 0,
    };
    // SAFETY: `c` is a valid C string and the array outlives the call.
    let rc = unsafe {
        libc::utimensat(
            libc::AT_FDCWD,
            c.as_ptr(),
            [t, t].as_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    ensure!(rc == 0, "setting time: {}", io::Error::last_os_error());
    Ok(())
}

pub fn unpack(r: &mut impl Read, dest: &Path) -> Result<()> {
    expect(r, MAGIC)?;
    node(r, dest)
}

fn node(r: &mut impl Read, dest: &Path) -> Result<()> {
    expect(r, b"(")?;
    expect(r, b"type")?;
    match token(r)?.as_slice() {
        b"regular" => {
            let mut mode = 0o444;
            let mut out = BufWriter::new(File::create_new(dest)?);
            let mut t = token(r)?;
            if t == b"executable" {
                expect(r, b"")?;
                mode = 0o555;
                t = token(r)?;
            }
            if t == b"contents" {
                let len = read_len(r)?;
                let copied = io::copy(&mut r.by_ref().take(len), &mut out)?;
                ensure!(copied == len, "archive ended early");
                skip_padding(r, len)?;
                t = token(r)?;
            }
            ensure!(t == b")", "unexpected data after a file in archive");
            out.flush()?;
            drop(out);
            freeze(dest, Some(mode))
        }
        b"symlink" => {
            expect(r, b"target")?;
            symlink(OsStr::from_bytes(&token(r)?), dest)?;
            expect(r, b")")?;
            freeze(dest, None)
        }
        b"directory" => {
            fs::create_dir(dest)?;
            loop {
                match token(r)?.as_slice() {
                    b")" => break,
                    b"entry" => {
                        expect(r, b"(")?;
                        expect(r, b"name")?;
                        let name = token(r)?;
                        let bad = name.is_empty()
                            || name == b"."
                            || name == b".."
                            || name.iter().any(|&c| c == b'/' || c == 0);
                        ensure!(!bad, "unsafe file name in archive");
                        expect(r, b"node")?;
                        node(r, &dest.join(OsStr::from_bytes(&name)))?;
                        expect(r, b")")?;
                    }
                    _ => bail!("unexpected entry in archive"),
                }
            }
            freeze(dest, Some(0o555))
        }
        other => bail!("unknown file type {:?}", String::from_utf8_lossy(other)),
    }
}

fn put(w: &mut impl Write, s: &[u8]) -> io::Result<()> {
    w.write_all(&(s.len() as u64).to_le_bytes())?;
    w.write_all(s)?;
    w.write_all(&[0; 8][..(8 - s.len() % 8) % 8])
}

/// Writes the archive of what is on disk now, to compare it with the original hash.
pub fn pack(path: &Path, w: &mut impl Write) -> Result<()> {
    put(w, MAGIC)?;
    pack_node(path, w)
}

fn pack_node(path: &Path, w: &mut impl Write) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    put(w, b"(")?;
    put(w, b"type")?;
    if meta.is_symlink() {
        put(w, b"symlink")?;
        put(w, b"target")?;
        put(w, fs::read_link(path)?.as_os_str().as_bytes())?;
    } else if meta.is_dir() {
        put(w, b"directory")?;
        let mut names: Vec<_> = fs::read_dir(path)?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()?;
        names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
        for name in names {
            put(w, b"entry")?;
            put(w, b"(")?;
            put(w, b"name")?;
            put(w, name.as_bytes())?;
            put(w, b"node")?;
            pack_node(&path.join(&name), w)?;
            put(w, b")")?;
        }
    } else {
        put(w, b"regular")?;
        if meta.permissions().mode() & 0o111 != 0 {
            put(w, b"executable")?;
            put(w, b"")?;
        }
        put(w, b"contents")?;
        w.write_all(&meta.len().to_le_bytes())?;
        let n = io::copy(&mut File::open(path)?.take(meta.len()), w)?;
        ensure!(n == meta.len(), "{} changed while reading", path.display());
        w.write_all(&[0; 8][..((8 - n % 8) % 8) as usize])?;
    }
    put(w, b")")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_keeps_content_modes_and_links() {
        let tmp = std::env::temp_dir().join(format!("revive-nar-{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("a/sub")).unwrap();
        fs::write(tmp.join("a/file"), b"hello").unwrap();
        fs::write(tmp.join("a/sub/run"), b"#!/bin/sh\n").unwrap();
        fs::set_permissions(tmp.join("a/sub/run"), fs::Permissions::from_mode(0o755)).unwrap();
        symlink("sub/run", tmp.join("a/link")).unwrap();
        let mut one = Vec::new();
        pack(&tmp.join("a"), &mut one).unwrap();
        unpack(&mut one.as_slice(), &tmp.join("b")).unwrap();
        let mut two = Vec::new();
        pack(&tmp.join("b"), &mut two).unwrap();
        assert_eq!(one, two);
        assert!(unpack(&mut &one[..one.len() / 2], &tmp.join("c")).is_err());
    }

    #[test]
    fn rejects_names_that_escape() {
        let mut evil = Vec::new();
        for t in [
            MAGIC,
            b"(",
            b"type",
            b"directory",
            b"entry",
            b"(",
            b"name",
            b"..",
            b"node",
        ] {
            put(&mut evil, t).unwrap();
        }
        let dest = std::env::temp_dir().join(format!("revive-evil-{}", std::process::id()));
        let err = unpack(&mut evil.as_slice(), &dest).unwrap_err();
        assert!(err.to_string().contains("unsafe"));
    }
}
