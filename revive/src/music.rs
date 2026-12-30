//! Music and internet radio. `revive music-host` plays and stays in the background, so music goes
//! on when the window is closed. The window and the taskbar talk to it over a socket, one line of
//! JSON for each message. It runs next to the desktop with memory of its own: when the PC runs
//! out of memory, apps are paused, the music is not.

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::codecs::registry::CodecRegistry;
use symphonia::core::errors::Error as Sound;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream, ReadOnlySource};
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTag};
use symphonia::core::units::Time;

const KINDS: [&str; 12] = [
    "mp3", "flac", "ogg", "oga", "opus", "m4a", "m4b", "aac", "wav", "aiff", "aif", "mp4",
];
/// Sound that is waiting to be played, about 1.3 seconds: enough to get through a PC that is
/// stuck for a moment.
const AHEAD: i32 = 512 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Song {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Disc times 1000 plus the number of the track.
    pub number: u64,
    /// In seconds.
    pub long: f64,
    pub cover: Option<String>,
}

fn home() -> Result<PathBuf> {
    Ok(std::env::var_os("HOME").context("no home folder")?.into())
}

fn socket() -> Result<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").context("not logged in")?;
    Ok(Path::new(&dir).join("revive-music"))
}

fn write_whole(to: &Path, data: &[u8]) -> Result<()> {
    fs::create_dir_all(to.parent().context("no folder")?)?;
    let new = to.with_extension("new");
    fs::write(&new, data)?;
    Ok(fs::rename(new, to)?)
}

// ---- The songs on this PC ----

/// The music folder. The user may have chosen another one in user-dirs.dirs.
fn folder(home: &Path) -> PathBuf {
    fs::read_to_string(home.join(".config/user-dirs.dirs"))
        .ok()
        .and_then(|t| {
            let line = t.lines().find_map(|l| l.strip_prefix("XDG_MUSIC_DIR="))?;
            let p = line.trim().trim_matches('"').to_owned();
            Some(p.replace("$HOME", &home.to_string_lossy()).into())
        })
        .unwrap_or_else(|| home.join("Music"))
}

fn is_song(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| KINDS.contains(&e.to_ascii_lowercase().as_str()))
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(all) = fs::read_dir(dir) else { return };
    for e in all.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if p.is_dir() {
            if depth < 12 {
                walk(&p, depth + 1, out);
            }
        } else if is_song(&p) {
            out.push(p);
        }
    }
}

fn open(
    source: Box<dyn MediaSource>,
    ext: Option<&str>,
    mime: Option<&str>,
) -> Result<Box<dyn FormatReader>> {
    let mut hint = Hint::new();
    if let Some(e) = ext {
        hint.with_extension(e);
    }
    if let Some(m) = mime {
        hint.mime_type(m);
    }
    symphonia::default::get_probe()
        .probe(
            &hint,
            MediaSourceStream::new(source, Default::default()),
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .context("this is no music file we know")
}

/// How long a file plays, in seconds. 0 if it does not say.
fn length(f: &dyn FormatReader) -> f64 {
    let track = f.default_track(TrackType::Audio).and_then(|t| {
        let base = t.time_base?;
        let n = t
            .duration
            .or(t.num_frames.map(symphonia::core::units::Duration::from))?;
        base.calc_duration(n)
    });
    track
        .or_else(|| {
            let m = f.media_info();
            m.time_base?.calc_duration(m.duration?)
        })
        .map_or(0.0, |t| t.as_secs_f64())
}

fn tags(rev: &MetadataRevision, song: &mut Song, covers: &Path) {
    let (mut disc, mut track) = (song.number / 1000, song.number % 1000);
    let set = |to: &mut String, s: &str| {
        if to.is_empty() {
            *to = s.trim().to_owned();
        }
    };
    let all = rev
        .media
        .tags
        .iter()
        .chain(rev.per_track.iter().flat_map(|t| &t.metadata.tags));
    for t in all.filter_map(|t| t.std.as_ref()) {
        match t {
            StandardTag::TrackTitle(s) => set(&mut song.title, s),
            StandardTag::Artist(s) => set(&mut song.artist, s),
            StandardTag::Album(s) => set(&mut song.album, s),
            StandardTag::TrackNumber(n) => track = *n % 1000,
            StandardTag::DiscNumber(n) => disc = *n,
            _ => {}
        }
    }
    song.number = disc * 1000 + track;
    if song.cover.is_none()
        && let Some(v) = rev.media.visuals.first()
    {
        let mut h = DefaultHasher::new();
        v.data.hash(&mut h);
        let end = if v.data.starts_with(b"\x89PNG") {
            "png"
        } else {
            "jpg"
        };
        let to = covers.join(format!("{:016x}.{end}", h.finish()));
        if to.exists() || write_whole(&to, &v.data).is_ok() {
            song.cover = Some(to.to_string_lossy().into_owned());
        }
    }
}

/// Everything about one file.
fn read_song(p: &Path, covers: &Path) -> Result<Song> {
    let ext = p.extension().and_then(|e| e.to_str());
    let mut f = open(Box::new(File::open(p)?), ext, None)?;
    ensure!(
        f.default_track(TrackType::Audio).is_some(),
        "there is no sound in it"
    );
    let mut song = Song {
        path: p.to_string_lossy().into_owned(),
        long: length(&*f),
        ..Song::default()
    };
    if let Some(rev) = f.metadata().skip_to_latest() {
        tags(rev, &mut song, covers);
    }
    let dir = p.parent().unwrap_or(p);
    if song.cover.is_none() {
        song.cover = [
            "cover.jpg",
            "folder.jpg",
            "cover.png",
            "folder.png",
            "Cover.jpg",
            "Folder.jpg",
        ]
        .iter()
        .map(|n| dir.join(n))
        .find(|c| c.exists())
        .map(|c| c.to_string_lossy().into_owned());
    }
    // Without tags, names such as "Artist - Title.mp3" say it.
    if song.title.is_empty() {
        let name = p.file_stem().unwrap_or_default().to_string_lossy();
        match name.split_once(" - ") {
            Some((a, t)) if song.artist.is_empty() && !a.chars().all(|c| c.is_ascii_digit()) => {
                (song.artist, song.title) = (a.trim().to_owned(), t.trim().to_owned());
            }
            _ => song.title = name.into_owned(),
        }
    }
    Ok(song)
}

/// Reads the music folder. Files that have not changed come from the last time.
fn scan(home: &Path) -> Vec<Song> {
    let cache = home.join(".cache/revive/music.json");
    let covers = home.join(".cache/revive/covers");
    let old: HashMap<String, (u64, u64, Song)> = fs::read(&cache)
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default();
    let mut files = Vec::new();
    walk(&folder(home), 0, &mut files);
    let mut new = HashMap::new();
    for p in files {
        let Ok(m) = p.metadata() else { continue };
        let time = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |t| t.as_secs());
        let key = p.to_string_lossy().into_owned();
        let song = match old.get(&key) {
            Some((t, s, song)) if (*t, *s) == (time, m.len()) => song.clone(),
            _ => match read_song(&p, &covers) {
                Ok(s) => s,
                Err(_) => continue,
            },
        };
        new.insert(key, (time, m.len(), song));
    }
    if let Ok(t) = serde_json::to_vec(&new) {
        let _ = write_whole(&cache, &t);
    }
    let mut songs: Vec<Song> = new.into_values().map(|v| v.2).collect();
    // Often only some songs of an album carry its cover.
    let of = |s: &Song| {
        let dir = Path::new(&s.path).parent().map(Path::to_owned);
        (s.album.clone(), dir)
    };
    let known: HashMap<_, _> = songs
        .iter()
        .filter(|s| !s.album.is_empty())
        .filter_map(|s| Some((of(s), s.cover.clone()?)))
        .collect();
    for s in songs.iter_mut().filter(|s| s.cover.is_none()) {
        s.cover = known.get(&of(s)).cloned();
    }
    songs.sort_by_cached_key(|s| {
        (
            s.artist.to_lowercase(),
            s.album.to_lowercase(),
            s.number,
            s.title.to_lowercase(),
        )
    });
    songs
}

// ---- Playing ----

enum Do {
    Play {
        what: Source,
        from: f64,
        id: u64,
        order: u64,
    },
    Stop,
    Seek(f64),
}

#[derive(Clone, Debug, PartialEq)]
enum Source {
    File(String),
    Radio(String),
}

enum Told {
    /// Seconds played, and the length.
    At(u64, f64, f64),
    /// What a radio station says it plays.
    Title(u64, String),
    Ended(u64),
    Failed(u64, String),
}

/// PipeWire's own player, which takes plain numbers.
struct Speaker {
    child: Child,
    rate: u32,
    channels: usize,
    written: u64,
}

/// A slider moves evenly for the ear with the third power, as everywhere in PipeWire.
fn loud(volume: f64) -> f64 {
    volume.powi(3)
}

impl Speaker {
    fn new(rate: u32, channels: usize, volume: f64) -> Result<Self> {
        let child = Command::new("pw-cat")
            .args(["--playback", "--raw", "--format=f32", "--latency=100ms"])
            .args([
                "--media-role=Music",
                "-P",
                "{ application.name = \"Music\" }",
            ])
            .arg(format!("--rate={rate}"))
            .arg(format!("--channels={channels}"))
            .arg(format!("--volume={}", loud(volume)))
            .arg("-")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("the sound system does not answer")?;
        if let Some(pipe) = &child.stdin {
            // SAFETY: only changes the size of a pipe that we own.
            unsafe { libc::fcntl(pipe.as_raw_fd(), libc::F_SETPIPE_SZ, AHEAD) };
        }
        Ok(Self {
            child,
            rate,
            channels,
            written: 0,
        })
    }
    fn write(&mut self, samples: &[f32]) -> Result<()> {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let pipe = self.child.stdin.as_mut().context("no pipe")?;
        pipe.write_all(&bytes).context("the sound system stopped")?;
        self.written += bytes.len() as u64;
        Ok(())
    }
    /// Seconds that are written but not played yet.
    fn waiting(&self) -> f64 {
        let mut n: libc::c_int = 0;
        if let Some(pipe) = &self.child.stdin {
            // SAFETY: writes one number into `n`.
            unsafe { libc::ioctl(pipe.as_raw_fd(), libc::FIONREAD, &mut n) };
        }
        f64::from(n) / f64::from(self.rate) / self.channels as f64 / 4.0
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Changes how loud the running player is.
fn set_volume(pid: u32, volume: f64) {
    let _ = Command::new("wpctl")
        .args([
            "set-volume",
            "-p",
            &pid.to_string(),
            &format!("{volume:.3}"),
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// What the player and the rest share.
#[derive(Default)]
struct Shared {
    /// Counts up with every new order. A running download stops when it sees another number.
    order: AtomicU64,
    /// In thousandths.
    volume: AtomicU64,
    /// Process of the speaker, 0 for none.
    pid: AtomicU64,
}

impl Shared {
    fn volume(&self) -> f64 {
        self.volume.load(Ordering::Relaxed) as f64 / 1000.0
    }
}

/// A radio station: a thread of its own reads the network, so that a slow station never keeps
/// the player from listening to the user.
struct Tune {
    /// The lock is never waited for: the library only wants to be sure.
    from: Mutex<Receiver<Vec<u8>>>,
    rest: Vec<u8>,
    at: usize,
    order: u64,
    shared: Arc<Shared>,
}

impl Read for Tune {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let mut waited = Duration::ZERO;
        while self.at == self.rest.len() {
            if self.shared.order.load(Ordering::Relaxed) != self.order {
                return Err(io::Error::other("stopped"));
            }
            let step = Duration::from_millis(100);
            let got = match self.from.lock() {
                Ok(from) => from.recv_timeout(step),
                Err(_) => return Ok(0),
            };
            match got {
                Ok(v) => (self.rest, self.at) = (v, 0),
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
                Err(RecvTimeoutError::Timeout) => {
                    waited += step;
                    if waited > Duration::from_secs(20) {
                        return Err(io::Error::other("the station does not answer"));
                    }
                }
            }
        }
        let n = b.len().min(self.rest.len() - self.at);
        b[..n].copy_from_slice(&self.rest[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// Stations mix the title into the sound: after every `every` bytes comes a length byte and that
/// many times 16 bytes of text. Splits it into sound for `sound` and titles for `title`.
fn untangle(
    r: &mut impl Read,
    every: usize,
    mut sound: impl FnMut(Vec<u8>) -> bool,
    mut title: impl FnMut(String),
) -> io::Result<()> {
    let mut left = every;
    let mut buf = [0u8; 4096];
    loop {
        let want = if every > 0 { left.min(4096) } else { 4096 };
        let n = r.read(&mut buf[..want])?;
        if n == 0 || !sound(buf[..n].to_vec()) {
            return Ok(());
        }
        if every == 0 {
            continue;
        }
        left -= n;
        if left == 0 {
            let mut len = [0];
            r.read_exact(&mut len)?;
            let mut text = vec![0; usize::from(len[0]) * 16];
            r.read_exact(&mut text)?;
            let text = String::from_utf8_lossy(&text);
            if let Some((_, rest)) = text.split_once("StreamTitle='") {
                let end = rest.find("';").unwrap_or(rest.len());
                title(rest[..end].trim_matches('\0').trim().to_owned());
            }
            left = every;
        }
    }
}

fn tune(
    url: &str,
    id: u64,
    order: u64,
    shared: &Arc<Shared>,
    tell: &Sender<Msg>,
) -> Result<(Tune, String)> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(12)))
        .user_agent("ReviveOS-Music/1")
        .build()
        .into();
    let mut url = url.to_owned();
    for _ in 0..3 {
        ensure!(
            url.starts_with("http://") || url.starts_with("https://"),
            "this is no web address"
        );
        let r = agent
            .get(&url)
            .header("Icy-MetaData", "1")
            .call()
            .context("the station does not answer")?;
        let head = |n: &str| {
            r.headers()
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned()
        };
        let kind = head("content-type").to_ascii_lowercase();
        let every: usize = head("icy-metaint").parse().unwrap_or(0);
        // A list with the real address in it.
        if kind.contains("mpegurl") || kind.contains("scpls") {
            let mut t = String::new();
            r.into_body()
                .into_reader()
                .take(1 << 16)
                .read_to_string(&mut t)?;
            ensure!(
                !t.contains("#EXT-X-"),
                "this kind of station is not supported"
            );
            let next = t
                .lines()
                .find_map(|l| l.find("http").map(|i| l[i..].trim()));
            url = next.context("the station's list is empty")?.to_owned();
            continue;
        }
        let (send, from): (SyncSender<Vec<u8>>, _) = sync_channel(64);
        let (tell, mut body) = (tell.clone(), r.into_body().into_reader());
        thread::spawn(move || {
            let _ = untangle(
                &mut body,
                every,
                |b| send.send(b).is_ok(),
                |t| {
                    let _ = tell.send(Msg::Told(Told::Title(id, t)));
                },
            );
        });
        let t = Tune {
            from: Mutex::new(from),
            rest: Vec::new(),
            at: 0,
            order,
            shared: shared.clone(),
        };
        return Ok((t, kind));
    }
    bail!("the station only leads to other addresses")
}

struct Song2Play {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    long: f64,
}

fn prepare(
    what: &Source,
    id: u64,
    order: u64,
    shared: &Arc<Shared>,
    tell: &Sender<Msg>,
) -> Result<Song2Play> {
    let format = match what {
        Source::File(p) => {
            let ext = Path::new(p).extension().and_then(|e| e.to_str());
            let file = File::open(p).context("the file is gone")?;
            open(Box::new(file), ext, None)?
        }
        Source::Radio(url) => {
            // Connecting may take long. The user can choose another station meanwhile.
            let (send, done) = channel();
            let (url, with, to) = (url.clone(), shared.clone(), tell.clone());
            thread::spawn(move || send.send(tune(&url, id, order, &with, &to)));
            let (t, mime) = loop {
                match done.recv_timeout(Duration::from_millis(100)) {
                    Ok(t) => break t?,
                    Err(RecvTimeoutError::Disconnected) => bail!("the station does not answer"),
                    Err(RecvTimeoutError::Timeout) => {
                        ensure!(shared.order.load(Ordering::Relaxed) == order, "stopped")
                    }
                }
            };
            open(Box::new(ReadOnlySource::new(t)), None, Some(&mime))
                .context("this station's sound is of a kind we cannot play")?
        }
    };
    let track = format
        .default_track(TrackType::Audio)
        .context("there is no sound in it")?;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .context("there is no sound in it")?;
    let mut codecs = CodecRegistry::new();
    symphonia::default::register_enabled_codecs(&mut codecs);
    codecs.register_audio_decoder::<symphonia_opus::OpusDecoder>();
    let decoder = codecs
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .context("this kind of sound cannot be played")?;
    let (track, long) = (track.id, length(&*format));
    Ok(Song2Play {
        format,
        decoder,
        track,
        long,
    })
}

/// The thread that plays: takes orders, and between them turns files into sound.
fn player(orders: &Receiver<Do>, tell: &Sender<Msg>, shared: &Arc<Shared>) {
    let mut speaker: Option<Speaker> = None;
    let mut next: Option<Do> = None;
    loop {
        let order = match next.take() {
            Some(o) => o,
            None => match orders.recv() {
                Ok(o) => o,
                Err(_) => return,
            },
        };
        let Do::Play {
            what,
            from,
            id,
            order,
        } = order
        else {
            // The list is over. Its last sound is still on the way to the speakers.
            if speaker.is_some() {
                thread::sleep(Duration::from_millis(300));
            }
            speaker = None;
            shared.pid.store(0, Ordering::Relaxed);
            continue;
        };
        match play(&what, from, (id, order), orders, tell, shared, &mut speaker) {
            Ok(Some(o)) => {
                // Another order came in between. The sound that waits is not wanted any more.
                speaker = None;
                shared.pid.store(0, Ordering::Relaxed);
                next = Some(o);
            }
            Ok(None) => {
                let _ = tell.send(Msg::Told(Told::Ended(id)));
            }
            Err(e) => {
                speaker = None;
                let _ = tell.send(Msg::Told(Told::Failed(id, e.to_string())));
            }
        }
    }
}

fn play(
    what: &Source,
    from: f64,
    (id, order): (u64, u64),
    orders: &Receiver<Do>,
    tell: &Sender<Msg>,
    shared: &Arc<Shared>,
    speaker: &mut Option<Speaker>,
) -> Result<Option<Do>> {
    let mut s = prepare(what, id, order, shared, tell)?;
    // Where the sound that goes into the speaker next belongs, in seconds.
    let mut at = 0.0;
    let mut wanted = (from > 0.0).then_some(from);
    let mut told = Instant::now() - Duration::from_secs(2);
    let mut samples: Vec<f32> = Vec::new();
    loop {
        match orders.try_recv() {
            Ok(Do::Seek(t)) => {
                wanted = Some(t);
                *speaker = None;
            }
            Ok(o) => return Ok(Some(o)),
            Err(_) => {}
        }
        if let Some(t) = wanted.take()
            && matches!(what, Source::File(_))
        {
            let t = if s.long > 0.0 {
                t.clamp(0.0, (s.long - 0.2).max(0.0))
            } else {
                t.max(0.0)
            };
            let to = SeekTo::Time {
                time: Time::try_from_secs_f64(t).context("not a time")?,
                track_id: Some(s.track),
            };
            if let Ok(there) = s.format.seek(SeekMode::Coarse, to) {
                s.decoder.reset();
                let base = s.format.tracks().iter().find(|x| x.id == s.track);
                at = base
                    .and_then(|x| x.time_base?.calc_time(there.actual_ts))
                    .map_or(t, |x| x.as_secs_f64());
            }
            told = Instant::now() - Duration::from_secs(2);
        }
        let packet = match s.format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Sound::IoError(e)) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(_) if shared.order.load(Ordering::Relaxed) != order => {
                return Ok(orders.recv().ok());
            }
            Err(e) => return Err(e).context("the sound is broken here"),
        };
        if packet.track_id != s.track {
            continue;
        }
        let sound = match s.decoder.decode(&packet) {
            Ok(b) => b,
            // One broken piece: go on with the next.
            Err(Sound::DecodeError(_)) => continue,
            Err(e) => return Err(e).context("the sound is broken here"),
        };
        let (rate, channels) = (sound.spec().rate(), sound.spec().channels().count());
        if channels == 0 || sound.frames() == 0 {
            continue;
        }
        at += sound.frames() as f64 / f64::from(rate);
        samples.resize(sound.samples_interleaved(), 0.0);
        sound.copy_to_slice_interleaved(&mut samples);
        if speaker
            .as_ref()
            .is_none_or(|s| (s.rate, s.channels) != (rate, channels))
        {
            *speaker = None;
            let new = Speaker::new(rate, channels, shared.volume())?;
            shared
                .pid
                .store(u64::from(new.child.id()), Ordering::Relaxed);
            *speaker = Some(new);
        }
        let out = speaker.as_mut().context("no speaker")?;
        out.write(&samples)?;
        if told.elapsed() >= Duration::from_millis(500) {
            told = Instant::now();
            let now = (at - out.waiting()).max(0.0);
            let _ = tell.send(Msg::Told(Told::At(id, now, s.long)));
        }
    }
    // The next song follows without a gap, but its name only shows when this one is over.
    while let Some(out) = speaker.as_ref() {
        let left = out.waiting();
        if left < 0.15 {
            break;
        }
        let _ = tell.send(Msg::Told(Told::At(id, at - left, s.long)));
        match orders.recv_timeout(Duration::from_secs_f64(left.min(0.3) / 2.0 + 0.02)) {
            Ok(Do::Seek(t)) => {
                *speaker = None;
                return Ok(Some(Do::Play {
                    what: what.clone(),
                    from: t,
                    id,
                    order,
                }));
            }
            Ok(o) => return Ok(Some(o)),
            Err(_) => {}
        }
    }
    Ok(None)
}

// ---- Finding stations ----

/// radio-browser.info, a free directory of stations kept by its listeners. It asks programs to
/// name themselves, to pick one of its servers by chance, and to report which station is played.
struct Directory {
    agent: ureq::Agent,
    servers: Vec<String>,
}

impl Directory {
    fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .user_agent("ReviveOS-Music/1")
            .build()
            .into();
        Self {
            agent,
            servers: Vec::new(),
        }
    }
    fn json(&self, url: &str) -> Result<Value> {
        let r = self.agent.get(url).call()?;
        Ok(serde_json::from_reader(
            r.into_body().into_reader().take(8 << 20),
        )?)
    }
    fn ask(&mut self, path: &str) -> Result<Value> {
        if self.servers.is_empty() {
            let all = self
                .json("https://all.api.radio-browser.info/json/servers")
                .context("the list of stations cannot be reached")?;
            let mut names: Vec<String> = all
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["name"].as_str())
                .filter(|n| n.ends_with(".radio-browser.info"))
                .map(str::to_owned)
                .collect();
            names.sort();
            names.dedup();
            self.servers = shuffled(names.len(), usize::MAX)
                .into_iter()
                .map(|i| names[i].clone())
                .collect();
        }
        while let Some(s) = self.servers.first() {
            match self.json(&format!("https://{s}{path}")) {
                Ok(v) => return Ok(v),
                Err(_) => self.servers.remove(0),
            };
        }
        bail!("the list of stations cannot be reached")
    }
    fn find(&mut self, v: &Value) -> Result<Vec<Value>> {
        let mut path =
            "/json/stations/search?limit=120&hidebroken=true&order=clickcount&reverse=true"
                .to_owned();
        for key in ["name", "tag", "countrycode"] {
            if let Some(t) = v[key].as_str().filter(|t| !t.is_empty()) {
                path += &format!("&{key}={}", encoded(t));
            }
        }
        let all = self.ask(&path)?;
        let mut seen = std::collections::HashSet::new();
        Ok(all
            .as_array()
            .into_iter()
            .flatten()
            // Stations of the "hls" kind cannot be played yet.
            .filter(|s| s["hls"] == 0)
            .filter(|s| {
                let c = s["codec"].as_str().unwrap_or_default();
                ["MP3", "AAC", "AAC+", "OGG", "OPUS", "FLAC"].contains(&c)
            })
            .filter(|s| seen.insert(s["url_resolved"].as_str().unwrap_or_default().to_owned()))
            .map(|s| {
                let tags: Vec<&str> = s["tags"]
                    .as_str()
                    .unwrap_or_default()
                    .split(',')
                    .filter(|t| !t.is_empty())
                    .take(3)
                    .collect();
                json!({
                    "id": s["stationuuid"], "name": s["name"].as_str().unwrap_or_default().trim(),
                    "url": s["url_resolved"], "country": s["countrycode"],
                    "about": tags.join(", "), "rate": s["bitrate"],
                })
            })
            .collect())
    }
}

/// A word as part of a web address.
fn encoded(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' => char::from(b).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Answers questions about stations, one after the other. Only the newest search counts.
fn directory(asked: &Receiver<Value>, tell: &Sender<Msg>) {
    let mut d = Directory::new();
    while let Ok(mut v) = asked.recv() {
        while let Ok(newer) = asked.try_recv() {
            v = newer;
        }
        if let Some(id) = v["click"].as_str() {
            let _ = d.ask(&format!("/json/url/{}", encoded(id)));
            continue;
        }
        let answer = match d.find(&v) {
            Ok(all) => json!({"found": all, "ask": v}),
            Err(e) => json!({"found": [], "ask": v, "why": e.to_string()}),
        };
        let _ = tell.send(Msg::Tell(answer));
    }
}

// ---- The service ----

enum Msg {
    /// A line from a client.
    Said(Value),
    Joined(UnixStream),
    Told(Told),
    Songs(Vec<Song>),
    Reconnect(u64),
    /// For every client.
    Tell(Value),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Station {
    id: String,
    name: String,
    url: String,
    #[serde(default)]
    about: String,
}

/// What is kept until the next time.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    volume: f64,
    shuffle: bool,
    /// "off", "all" or "one".
    repeat: String,
    stations: Vec<Station>,
    /// Paths of the songs the user likes.
    liked: Vec<String>,
    list: Vec<String>,
    at: usize,
    second: f64,
}

impl Default for Kept {
    fn default() -> Self {
        Self {
            volume: 0.8,
            shuffle: false,
            repeat: "off".to_owned(),
            stations: Vec::new(),
            liked: Vec::new(),
            list: Vec::new(),
            at: 0,
            second: 0.0,
        }
    }
}

struct Service {
    home: PathBuf,
    kept: Kept,
    songs: HashMap<String, Song>,
    /// The order of `kept.list` that is really played.
    order: Vec<usize>,
    radio: Option<Station>,
    title: String,
    /// Seconds of the station so far.
    heard: f64,
    playing: bool,
    long: f64,
    error: String,
    /// Number of the running order. Older messages are ignored.
    id: u64,
    tries: u32,
    clients: Vec<UnixStream>,
    orders: Sender<Do>,
    stations: Sender<Value>,
    shared: Arc<Shared>,
    me: Sender<Msg>,
    saved: Instant,
}

fn shuffled(n: usize, first: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    let mut seed = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |t| t.as_nanos() as u64)
        | 1;
    for i in (1..n).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        v.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    if let Some(i) = v.iter().position(|x| *x == first) {
        v.swap(0, i);
    }
    v
}

impl Service {
    fn song(&mut self) -> Option<Song> {
        let p = self.kept.list.get(self.kept.at)?.clone();
        if !self.songs.contains_key(&p) {
            let covers = self.home.join(".cache/revive/covers");
            let s = read_song(Path::new(&p), &covers).unwrap_or_else(|_| Song {
                title: Path::new(&p)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                path: p.clone(),
                ..Song::default()
            });
            self.songs.insert(p.clone(), s);
        }
        self.songs.get(&p).cloned()
    }
    fn state(&mut self) -> Value {
        let now = match &self.radio {
            Some(r) => {
                json!({"title": if self.title.is_empty() { &r.name } else { &self.title }, "artist": if self.title.is_empty() { "" } else { &r.name }, "radio": r.id, "path": ""})
            }
            None => match self.song() {
                Some(s) => {
                    json!({"title": s.title, "artist": s.artist, "album": s.album, "cover": s.cover, "path": s.path})
                }
                None => Value::Null,
            },
        };
        json!({"state": {
            "now": now, "playing": self.playing, "at": if self.radio.is_some() { self.heard } else { self.kept.second }, "long": self.long, "volume": self.kept.volume,
            "shuffle": self.kept.shuffle, "repeat": self.kept.repeat, "stations": self.kept.stations, "liked": self.kept.liked, "error": self.error,
        }})
    }
    fn say(&mut self, v: &Value) {
        let line = format!("{v}\n");
        // A client that does not listen any more is forgotten.
        self.clients
            .retain_mut(|c| c.write_all(line.as_bytes()).is_ok());
    }
    fn tell_state(&mut self) {
        let v = self.state();
        self.say(&v);
    }
    fn save(&mut self) {
        self.saved = Instant::now();
        if let Ok(t) = serde_json::to_vec(&self.kept) {
            let _ = write_whole(&self.home.join(".local/state/revive/music.json"), &t);
        }
    }
    fn begin(&mut self, from: f64) {
        self.id += 1;
        self.error.clear();
        let what = match &self.radio {
            Some(r) => Source::Radio(r.url.clone()),
            None => match self.kept.list.get(self.kept.at) {
                Some(p) => Source::File(p.clone()),
                None => return,
            },
        };
        self.playing = true;
        if self.radio.is_some() {
            self.heard = 0.0;
        } else {
            self.kept.second = from;
        }
        self.long = 0.0;
        let id = self.id;
        let order = self.shared.order.fetch_add(1, Ordering::Relaxed) + 1;
        let _ = self.orders.send(Do::Play {
            what,
            from,
            id,
            order,
        });
    }
    fn stop(&mut self) {
        self.playing = false;
        self.id += 1;
        self.shared.order.fetch_add(1, Ordering::Relaxed);
        let _ = self.orders.send(Do::Stop);
    }
    fn pause(&mut self) {
        self.stop();
        self.save();
    }
    /// The next song, or false if the list is over. `by_hand`: the user asked for it.
    fn step(&mut self, back: bool, by_hand: bool) -> bool {
        if self.radio.is_some() || self.kept.list.is_empty() {
            return false;
        }
        if self.kept.repeat == "one" && !by_hand {
            self.begin(0.0);
            return true;
        }
        let n = self.order.len();
        let i = self
            .order
            .iter()
            .position(|x| *x == self.kept.at)
            .unwrap_or(0);
        let next = if back {
            i.checked_sub(1)
                .or((self.kept.repeat == "all").then_some(n - 1))
                .unwrap_or(0)
        } else if i + 1 < n {
            i + 1
        } else if self.kept.repeat == "all" {
            0
        } else {
            return false;
        };
        self.kept.at = self.order[next];
        self.title.clear();
        self.begin(0.0);
        true
    }
    fn reorder(&mut self) {
        let n = self.kept.list.len();
        self.order = if self.kept.shuffle {
            shuffled(n, self.kept.at)
        } else {
            (0..n).collect()
        };
    }
    /// Does what a client asks for.
    fn said(&mut self, v: &Value) {
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
        match v["do"].as_str().unwrap_or_default() {
            "play" => {
                let list: Vec<String> = v["songs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect();
                if list.is_empty() {
                    return;
                }
                self.kept.at = (v["at"].as_u64().unwrap_or(0) as usize).min(list.len() - 1);
                self.kept.list = list;
                self.radio = None;
                self.title.clear();
                self.reorder();
                self.begin(0.0);
                self.save();
            }
            "radio" => {
                self.radio = Some(Station {
                    id: text("id"),
                    name: text("name"),
                    url: text("url"),
                    about: String::new(),
                });
                self.title.clear();
                self.tries = 0;
                self.begin(0.0);
                let _ = self.stations.send(json!({"click": text("id")}));
            }
            "find" => {
                let _ = self.stations.send(v.clone());
                return;
            }
            // These songs come right after the one that plays.
            "after" => {
                let new: Vec<String> = v["songs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|s| s.as_str().map(str::to_owned))
                    .collect();
                let first = self.kept.list.len();
                let here = self.order.iter().position(|x| *x == self.kept.at);
                let to = here.map_or(0, |i| i + 1);
                self.order.splice(to..to, first..first + new.len());
                self.kept.list.extend(new);
            }
            "like" => {
                let p = text("song");
                if self.kept.liked.contains(&p) {
                    self.kept.liked.retain(|x| *x != p);
                } else {
                    self.kept.liked.push(p);
                }
                self.save();
            }
            "toggle" if self.playing => self.pause(),
            "pause" if self.playing => self.pause(),
            "toggle" | "go" if !self.playing => {
                self.tries = 0;
                self.begin(if self.radio.is_some() {
                    0.0
                } else {
                    self.kept.second
                });
            }
            "stop" => self.pause(),
            "next" => {
                self.step(false, true);
            }
            "back" => {
                // First back to the start of the song, like every player.
                if self.kept.second > 4.0 && self.radio.is_none() {
                    self.begin(0.0);
                } else {
                    self.step(true, true);
                }
            }
            "seek" => {
                let t = v["to"].as_f64().unwrap_or(0.0).max(0.0);
                if self.radio.is_none() {
                    self.kept.second = t;
                    if self.playing {
                        let _ = self.orders.send(Do::Seek(t));
                    }
                }
            }
            "volume" => {
                self.kept.volume = v["to"].as_f64().unwrap_or(0.8).clamp(0.0, 1.0);
                self.shared
                    .volume
                    .store((self.kept.volume * 1000.0) as u64, Ordering::Relaxed);
                let pid = self.shared.pid.load(Ordering::Relaxed);
                if pid > 0 {
                    set_volume(pid as u32, self.kept.volume);
                }
            }
            "shuffle" => {
                self.kept.shuffle = v["to"].as_bool().unwrap_or(!self.kept.shuffle);
                self.reorder();
            }
            "repeat" => {
                self.kept.repeat = match text("to").as_str() {
                    t @ ("all" | "one") => t.to_owned(),
                    _ => "off".to_owned(),
                }
            }
            "keep" => {
                let Ok(s) = serde_json::from_value::<Station>(v["station"].clone()) else {
                    return;
                };
                if self.kept.stations.iter().any(|x| x.id == s.id) {
                    self.kept.stations.retain(|x| x.id != s.id);
                } else {
                    self.kept.stations.push(s);
                }
                self.save();
            }
            "songs" => {
                let (home, me) = (self.home.clone(), self.me.clone());
                thread::spawn(move || {
                    let _ = me.send(Msg::Songs(scan(&home)));
                });
                return;
            }
            _ => return,
        }
        self.tell_state();
    }
    fn told(&mut self, t: Told) {
        match t {
            Told::At(id, at, long) if id == self.id => {
                if self.radio.is_some() {
                    self.heard = at;
                } else {
                    self.kept.second = at;
                }
                let first = self.long != long;
                self.long = long;
                self.tries = 0;
                if first {
                    self.tell_state();
                } else {
                    self.say(&json!({"at": at}));
                }
                // So that a power cut does not lose the place.
                if self.saved.elapsed() > Duration::from_secs(30) {
                    self.save();
                }
            }
            Told::Title(id, t) if id == self.id && t != self.title => {
                self.title = t;
                self.tell_state();
            }
            Told::Ended(id) if id == self.id => {
                if self.radio.is_some() {
                    return self.again(id, "The station stopped sending".to_owned());
                }
                if !self.step(false, false) {
                    self.kept.second = 0.0;
                    self.stop();
                }
                self.tell_state();
            }
            Told::Failed(id, why) if id == self.id => {
                if self.radio.is_some() {
                    return self.again(id, why);
                }
                // One broken file does not end the music.
                let title = self.song().map(|s| s.title).unwrap_or_default();
                self.tries += 1;
                if self.tries > 5 || !self.step(false, true) {
                    self.playing = false;
                }
                self.error = format!("{title}: {why}");
                self.tell_state();
            }
            _ => {}
        }
    }
    /// A station that broke off is tried a few more times.
    fn again(&mut self, id: u64, why: String) {
        self.tries += 1;
        if self.tries > 4 {
            self.playing = false;
            self.error = why;
            return self.tell_state();
        }
        let (me, wait) = (self.me.clone(), u64::from(self.tries));
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(wait));
            let _ = me.send(Msg::Reconnect(id));
        });
    }
}

/// Tells the taskbar that there is something to listen to.
fn ring() {
    let shell = "/run/current-system/desktop/shell.qml";
    let _ = Command::new("quickshell")
        .args(["-p", shell, "ipc", "call", "music", "up"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|mut c| thread::spawn(move || c.wait()));
}

pub fn host() -> Result<()> {
    let path = socket()?;
    if UnixStream::connect(&path).is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(&path);
    let door = UnixListener::bind(&path).context("opening the music socket")?;
    let home = home()?;
    let kept: Kept = fs::read(home.join(".local/state/revive/music.json"))
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_default();
    let (me, inbox) = channel();
    let (orders, taken) = channel();
    let shared = Arc::new(Shared::default());
    shared
        .volume
        .store((kept.volume * 1000.0) as u64, Ordering::Relaxed);
    let (tell, with) = (me.clone(), shared.clone());
    thread::Builder::new()
        .name("player".to_owned())
        .spawn(move || player(&taken, &tell, &with))?;
    let (stations, asked) = channel();
    let answers = me.clone();
    thread::spawn(move || directory(&asked, &answers));
    let joins = me.clone();
    thread::spawn(move || {
        for c in door.incoming().flatten() {
            let _ = c.set_write_timeout(Some(Duration::from_secs(2)));
            let (Ok(ears), says) = (c.try_clone(), joins.clone()) else {
                continue;
            };
            let _ = joins.send(Msg::Joined(c));
            thread::spawn(move || {
                for line in BufReader::new(ears).lines().map_while(Result::ok) {
                    if let Ok(v) = serde_json::from_str(&line) {
                        let _ = says.send(Msg::Said(v));
                    }
                }
            });
        }
    });
    let mut s = Service {
        home,
        kept,
        songs: HashMap::new(),
        order: Vec::new(),
        radio: None,
        title: String::new(),
        heard: 0.0,
        playing: false,
        long: 0.0,
        error: String::new(),
        id: 0,
        tries: 0,
        clients: Vec::new(),
        orders,
        stations,
        shared,
        me,
        saved: Instant::now(),
    };
    s.reorder();
    if let Some(song) = s.song() {
        s.long = song.long;
    }
    ring();
    let mut idle = Instant::now();
    loop {
        match inbox.recv_timeout(Duration::from_secs(20)) {
            Ok(Msg::Said(v)) => s.said(&v),
            Ok(Msg::Told(t)) => s.told(t),
            Ok(Msg::Joined(c)) => {
                s.clients.push(c);
                s.tell_state();
            }
            Ok(Msg::Songs(all)) => {
                s.say(&json!({"songs": all}));
                s.songs = all.into_iter().map(|x| (x.path.clone(), x)).collect();
            }
            Ok(Msg::Reconnect(id)) => {
                if s.playing && id == s.id {
                    s.begin(0.0);
                }
            }
            Ok(Msg::Tell(v)) => s.say(&v),
            Err(RecvTimeoutError::Timeout) => {
                // Finds out which windows were closed.
                s.say(&json!({}));
                // Only the taskbar is left and nothing plays: give the memory back.
                if !s.playing && s.clients.len() < 2 && idle.elapsed() > Duration::from_secs(300) {
                    s.save();
                    let _ = fs::remove_file(&path);
                    return Ok(());
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        idle = Instant::now();
    }
}

/// Connects to the service and starts it if needed.
fn reach() -> Result<UnixStream> {
    let path = socket()?;
    if let Ok(s) = UnixStream::connect(&path) {
        return Ok(s);
    }
    let me = std::env::current_exe()?;
    let done = Command::new("systemd-run")
        .args(["--user", "--quiet", "--collect", "--unit=revive-music"])
        .args(["--slice=session.slice", "-p", "MemoryMin=48M"])
        .args(["-p", "CPUWeight=500"])
        .arg(me)
        .arg("music-host")
        .status();
    if !done.is_ok_and(|s| s.success()) {
        // It may be starting right now, because somebody else asked too.
        eprintln!("the music service is already starting");
    }
    for _ in 0..50 {
        if let Ok(s) = UnixStream::connect(&path) {
            return Ok(s);
        }
        thread::sleep(Duration::from_millis(100));
    }
    bail!("the music service does not start")
}

/// `revive music toggle|next|back|stop` or files to play, for keys and scripts.
pub fn command(args: &[String]) -> Result<()> {
    let first = args.first().map_or("toggle", String::as_str);
    let v = match first {
        "toggle" | "next" | "back" | "stop" => json!({"do": first}),
        _ => {
            let files: Vec<String> = args
                .iter()
                .map(|a| {
                    fs::canonicalize(a)
                        .map(|p| p.to_string_lossy().into_owned())
                        .with_context(|| format!("{a} is not there"))
                })
                .collect::<Result<_>>()?;
            json!({"do": "play", "songs": files})
        }
    };
    let mut s = reach()?;
    s.write_all(format!("{v}\n").as_bytes())?;
    // The answer shows that it has arrived.
    let mut r = BufReader::new(s);
    for _ in 0..2 {
        r.read_line(&mut String::new())?;
    }
    Ok(())
}

/// Connects a window's input and output with the service.
pub fn link() -> Result<()> {
    let s = reach()?;
    let mut to = s.try_clone()?;
    let out = Arc::new(Mutex::new(io::stdout()));
    thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut to);
        std::process::exit(0);
    });
    for line in BufReader::new(s).lines() {
        let mut o = out.lock().map_err(|_| anyhow::anyhow!("output is gone"))?;
        writeln!(o, "{}", line?)?;
        o.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn titles_are_taken_out_of_the_sound() -> Result<()> {
        let mut b = Vec::new();
        for (part, title) in [
            (b"aaaaa", "StreamTitle='It's Me - Song';"),
            (b"bbbbb", ""),
            (b"ccccc", "StreamTitle='';"),
        ] {
            b.extend(part);
            let mut t = title.as_bytes().to_vec();
            t.resize(title.len().next_multiple_of(16), 0);
            b.push((t.len() / 16) as u8);
            b.extend(t);
        }
        b.extend(b"dd");
        let (mut sound, mut titles) = (Vec::new(), Vec::new());
        untangle(
            &mut Cursor::new(b),
            5,
            |s| {
                sound.extend(s);
                true
            },
            |t| titles.push(t),
        )?;
        assert_eq!(sound, b"aaaaabbbbbcccccdd");
        assert_eq!(titles, ["It's Me - Song", ""]);
        Ok(())
    }

    #[test]
    fn shuffle_plays_everything_once() {
        let mut v = shuffled(50, 7);
        assert_eq!(v[0], 7);
        v.sort_unstable();
        assert_eq!(v, (0..50).collect::<Vec<_>>());
    }

    /// A second of a tone as a WAV file, by hand.
    fn wav(p: &Path) -> Result<()> {
        let data: Vec<u8> = (0..8000i32)
            .map(|i| ((f64::from(i) * 0.3).sin() * 9000.0) as i16)
            .flat_map(i16::to_le_bytes)
            .collect();
        let n: u32 = data.len() as u32;
        let mut b = b"RIFF".to_vec();
        b.extend((36 + n).to_le_bytes());
        b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        b.extend(8000u32.to_le_bytes());
        b.extend(16000u32.to_le_bytes());
        b.extend(b"\x02\0\x10\0data");
        b.extend(n.to_le_bytes());
        b.extend(data);
        Ok(fs::write(p, b)?)
    }

    #[test]
    fn finds_the_songs() -> Result<()> {
        let home = std::env::temp_dir().join(format!("revive-music-{}", std::process::id()));
        fs::create_dir_all(home.join("Music/An album"))?;
        wav(&home.join("Music/An album/The Band - First.wav"))?;
        wav(&home.join("Music/02.wav"))?;
        fs::write(home.join("Music/broken.mp3"), b"not music at all")?;
        fs::write(home.join("Music/notes.txt"), b"text")?;
        fs::write(home.join("Music/An album/cover.jpg"), b"x")?;
        for _ in 0..2 {
            // The second time from what was kept.
            let all = scan(&home);
            assert_eq!(all.len(), 2, "{all:?}");
            assert_eq!(
                (all[1].artist.as_str(), all[1].title.as_str()),
                ("The Band", "First")
            );
            assert!((all[1].long - 1.0).abs() < 0.01 && all[1].cover.is_some());
            assert_eq!(all[0].title, "02");
        }
        fs::remove_dir_all(&home)?;
        Ok(())
    }
}
