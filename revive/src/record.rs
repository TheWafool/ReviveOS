//! `revive record-host FILE`: records the microphone into a WAV file for the recorder window.
//! It says how loud it is 20 times a second. A line on the input pauses or goes on; when the
//! input ends, the recording is finished. The file is complete at every moment, so a power cut
//! costs at most one second.

use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::fs::{self, File};
use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const RATE: u32 = 48_000;
/// Bytes of a twentieth of a second: one channel, two bytes for each number.
const STEP: usize = RATE as usize / 10;

fn header(bytes: u32) -> [u8; 44] {
    let mut h = [0; 44];
    let mut put = |at: usize, b: &[u8]| h[at..at + b.len()].copy_from_slice(b);
    put(0, b"RIFF");
    put(4, &bytes.saturating_add(36).to_le_bytes());
    put(8, b"WAVEfmt ");
    put(16, &16u32.to_le_bytes());
    put(20, &1u16.to_le_bytes());
    put(22, &1u16.to_le_bytes());
    put(24, &RATE.to_le_bytes());
    put(28, &(RATE * 2).to_le_bytes());
    put(32, &2u16.to_le_bytes());
    put(34, &16u16.to_le_bytes());
    put(36, b"data");
    put(40, &bytes.to_le_bytes());
    h
}

/// How loud a piece is, from 0 to 1, the way ears count: 60 dB below the loudest is 0.
fn level(piece: &[u8]) -> f64 {
    let top = piece
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| f64::from(i16::from_le_bytes(*b)).abs())
        .fold(0.0, f64::max);
    if top < 1.0 {
        return 0.0;
    }
    (1.0 + 20.0 * (top / 32768.0).log10() / 60.0).clamp(0.0, 1.0)
}

pub fn host(file: &Path) -> Result<()> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).context("making the folder for recordings")?;
    }
    let mut out = File::create_new(file).context("creating the recording")?;
    out.write_all(&header(0))?;
    let mut child = Command::new("pw-cat")
        .args(["--record", "--raw", "--format=s16", "--channels=1"])
        .arg(format!("--rate={RATE}"))
        .args(["--latency=50ms", "--media-role=Production", "-"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .stdin(Stdio::null())
        .spawn()
        .context("the sound system does not answer")?;
    let mut sound = child.stdout.take().context("no sound")?;
    let (paused, over) = (
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicBool::new(false)),
    );
    let (p, o) = (paused.clone(), over.clone());
    let pid = child.id();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            p.store(line == "pause", Ordering::Relaxed);
        }
        o.store(true, Ordering::Relaxed);
        // Without a microphone nothing ever arrives, and the reading would wait forever.
        std::thread::sleep(Duration::from_millis(400));
        // SAFETY: ends the program started above, which is only waited for after this.
        unsafe { libc::kill(pid as i32, libc::SIGTERM) };
    });
    let mut piece = vec![0; STEP];
    let (mut bytes, mut saved) = (0u32, 0u32);
    let mut finish = |bytes: u32| -> Result<()> {
        out.seek(SeekFrom::Start(0))?;
        out.write_all(&header(bytes))?;
        out.seek(SeekFrom::End(0))?;
        Ok(())
    };
    let mut writer = File::options().append(true).open(file)?;
    while !over.load(Ordering::Relaxed) && sound.read_exact(&mut piece).is_ok() {
        let loud = level(&piece);
        // A WAV file ends at 4 GB, which is 12 hours.
        if !paused.load(Ordering::Relaxed) && bytes < u32::MAX - 100_000 {
            writer
                .write_all(&piece)
                .context("the drive is full or cannot be written")?;
            bytes += STEP as u32;
        }
        if bytes - saved >= RATE * 2 {
            finish(bytes)?;
            saved = bytes;
        }
        println!(
            "{}",
            json!({"level": loud, "at": f64::from(bytes) / f64::from(RATE * 2)})
        );
    }
    finish(bytes)?;
    writer.sync_all()?;
    let _ = child.kill();
    let _ = child.wait();
    if bytes == 0 {
        fs::remove_file(file)?;
    }
    ensure!(bytes > 0, "no sound came from the microphone");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_header() {
        let loud: Vec<u8> = [0i16, -32768, 5]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        assert_eq!(level(&loud), 1.0);
        assert_eq!(level(&[0; 8]), 0.0);
        let half: Vec<u8> = 1036i16.to_le_bytes().to_vec();
        assert!((level(&half) - 0.5).abs() < 0.01);
        let h = header(96_000);
        assert_eq!(&h[40..], &96_000u32.to_le_bytes());
        assert_eq!(&h[24..28], &48_000u32.to_le_bytes());
    }
}
