//! Background cover loading: decode + downscale off the UI thread into thumbnail files that QML shows.
//! They are cached on disk (`~/.cache/mpdgrid/covers`), keyed by track, its mtime and size.
//! Source order: image file in the album directory, then art embedded in the track (via MPD `readpicture`), then MPD `albumart`.

use crate::app::Player;
use qtbridge::QThreadHandle;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// What identifies a cover: its image file or, failing that, the track whose embedded art or MPD's `albumart` it is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Cover {
    pub file: Option<PathBuf>,
    /// MPD-relative path of a track in the album.
    pub track: String,
    /// Last-modified time of that track; changes when the file (and its art) is replaced.
    pub stamp: String,
}

/// A cover at one thumbnail size.
type Key = (Cover, u32);
/// The jobs waiting for a worker (the most recent is taken first) and the signal that wakes the workers.
type Queue = Arc<(Mutex<Vec<Key>>, Condvar)>;

/// MPD allows 10 connections by default, so loading is capped well below that.
const WORKERS: usize = 4;

/// The cover cache: which thumbnails are on disk, and a pool of loader threads for the rest.
pub struct Covers {
    addr: String,
    disk: PathBuf,
    /// `None` while loading, and for good if it failed.
    cache: HashMap<Key, Option<PathBuf>>,
    queue: Queue,
    player: Arc<QThreadHandle<Player>>,
    started: bool,
}

impl Covers {
    /// Makes an empty cache; `addr` is MPD's address, for covers that are embedded in the music files.
    pub fn new(addr: String, player: Arc<QThreadHandle<Player>>) -> Self {
        let disk = crate::config::cache_dir().join("covers");
        Self { addr, disk, cache: HashMap::new(), queue: Default::default(), player, started: false }
    }

    /// Returns the thumbnail file if it exists; otherwise queues it for loading and returns None.
    /// `size` is the max edge in pixels.
    pub fn get(&mut self, cover: &Cover, size: u32) -> Option<PathBuf> {
        let key = (cover.clone(), size);
        if let Some(file) = self.cache.get(&key) {
            return file.clone();
        }
        let file = self.disk.join(format!("{:016x}.jpg", cache_key(cover, size)));
        let found = file.exists().then(|| file.clone());
        self.cache.insert(key.clone(), found.clone());
        if found.is_none() {
            if !self.started {
                self.started = true;
                for _ in 0..WORKERS {
                    let (q, player, addr, disk) =
                        (self.queue.clone(), self.player.clone(), self.addr.clone(), self.disk.clone());
                    std::thread::spawn(move || worker(q, player, addr, disk));
                }
            }
            self.queue.0.lock().unwrap().push(key);
            self.queue.1.notify_one();
        }
        found
    }

    /// A worker finished a cover.
    fn done(&mut self, key: Key, file: Option<PathBuf>) {
        self.cache.insert(key, file);
    }
}

/// Takes the most recently requested cover first, so what scrolls into view loads first.
fn worker(queue: Queue, player: Arc<QThreadHandle<Player>>, addr: String, disk: PathBuf) {
    let (jobs, wake) = &*queue;
    loop {
        let key = {
            let mut jobs = jobs.lock().unwrap();
            loop {
                if let Some(k) = jobs.pop() {
                    break k;
                }
                jobs = wake.wait(jobs).unwrap();
            }
        };
        let file = load(&key.0, &addr, key.1, &disk);
        player.invoke_mut(move |p| {
            if let Some(covers) = &mut p.covers {
                covers.done(key, file);
            }
            p.cover_ready();
        });
    }
}

/// Makes a thumbnail from the source and writes it to the disk cache.
fn load(cover: &Cover, addr: &str, size: u32, disk: &Path) -> Option<PathBuf> {
    let bytes = cover
        .file
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .or_else(|| binary(addr, "readpicture", &cover.track))
        .or_else(|| binary(addr, "albumart", &cover.track))?;
    let thumb = image::load_from_memory(&bytes).ok()?.thumbnail(size, size);
    let file = disk.join(format!("{:016x}.jpg", cache_key(cover, size)));
    // Write-then-rename so a crash never leaves a half-written file behind.
    let tmp = file.with_extension("tmp");
    std::fs::create_dir_all(disk).ok()?;
    thumb.to_rgb8().save_with_format(&tmp, image::ImageFormat::Jpeg).ok()?;
    std::fs::rename(&tmp, &file).ok()?;
    Some(file)
}

/// Not stable across Rust versions, which only costs a one-time cache miss.
fn cache_key(cover: &Cover, size: u32) -> u64 {
    let mut h = DefaultHasher::new();
    (&cover.track, &cover.stamp, size).hash(&mut h);
    if let Some(p) = &cover.file {
        (p, std::fs::metadata(p).and_then(|m| m.modified()).ok()).hash(&mut h);
    }
    h.finish()
}

/// MPD binary-response command (`readpicture` / `albumart`); the `mpd` crate lacks `readpicture`.
/// Reply per chunk: `size: N`, `type: ..`, `binary: M`, M raw bytes, newline, `OK`. A bare `OK` means no picture.
fn binary(addr: &str, cmd: &str, track: &str) -> Option<Vec<u8>> {
    let mut sock = TcpStream::connect(addr).ok()?;
    sock.set_nodelay(true).ok()?; // otherwise Nagle + delayed ACK stall every small request
    sock.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let mut r = BufReader::new(sock.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?; // greeting
    // MPD sends binary data in 8 KiB chunks by default; one round trip per chunk is slow.
    sock.write_all(b"binarylimit 1048576\n").ok()?;
    line.clear();
    r.read_line(&mut line).ok()?; // OK (older MPD answers ACK; the default limit then still works)
    let path = track.replace('\\', "\\\\").replace('"', "\\\"");
    let mut buf = Vec::new();
    loop {
        // One write per request: several small writes are what triggers the stall.
        sock.write_all(format!("{cmd} \"{path}\" {}\n", buf.len()).as_bytes()).ok()?;
        let (mut total, mut got) = (None, 0usize);
        loop {
            line.clear();
            r.read_line(&mut line).ok()?;
            let l = line.trim_end();
            if l == "OK" {
                break;
            } else if l.starts_with("ACK") || l.is_empty() {
                return None;
            } else if let Some(v) = l.strip_prefix("size: ") {
                total = v.parse::<usize>().ok();
            } else if let Some(v) = l.strip_prefix("binary: ") {
                got = v.parse().ok()?;
                let mut chunk = vec![0; got];
                r.read_exact(&mut chunk).ok()?;
                buf.extend(chunk);
                r.read_exact(&mut [0u8; 1]).ok()?; // trailing newline
            }
        }
        match total {
            Some(t) if buf.len() < t && got > 0 => continue,
            Some(_) => return Some(buf),
            None => return None,
        }
    }
}
