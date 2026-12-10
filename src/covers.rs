//! Background cover loading: decode + downscale off the UI thread, cache GPU textures.
//! Thumbnails are also cached on disk (`~/.cache/mpdgrid/covers`), keyed by track, its mtime and size.
//! Source order: image file in the album directory, then art embedded in the track (via MPD `readpicture`), then MPD `albumart`.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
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

/// The cover cache the pages draw from: textures in memory, thumbnails on disk, and a pool of loader threads.
pub struct Covers {
    addr: String,
    disk: Option<PathBuf>,
    cache: HashMap<Key, Option<TextureHandle>>, // None = failed to load
    pending: HashSet<Key>,
    queue: Queue,
    started: bool,
    tx: Sender<(Key, Option<ColorImage>)>,
    rx: Receiver<(Key, Option<ColorImage>)>,
}

impl Covers {
    /// Makes an empty cache; `addr` is MPD's address, for covers that are embedded in the music files.
    pub fn new(addr: String) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            addr,
            disk: crate::config::dirs().map(|d| d.cache.join("covers")),
            cache: HashMap::new(),
            pending: HashSet::new(),
            queue: Default::default(),
            started: false,
            tx,
            rx,
        }
    }

    /// Returns the texture if loaded; otherwise queues it for loading and returns None.
    /// `size` is the max edge in pixels of the stored thumbnail.
    pub fn get(&mut self, ctx: &Context, cover: &Cover, size: u32) -> Option<TextureHandle> {
        if !self.started {
            self.started = true;
            for _ in 0..WORKERS {
                let (q, tx, ctx, addr, disk) =
                    (self.queue.clone(), self.tx.clone(), ctx.clone(), self.addr.clone(), self.disk.clone());
                std::thread::spawn(move || worker(q, tx, ctx, addr, disk));
            }
        }
        for (key, img) in self.rx.try_iter() {
            self.pending.remove(&key);
            let tex = img.map(|i| ctx.load_texture(key.0.track.as_str(), i, TextureOptions::LINEAR));
            self.cache.insert(key, tex);
        }
        let key = (cover.clone(), size);
        if let Some(tex) = self.cache.get(&key) {
            return tex.clone();
        }
        if self.pending.insert(key.clone()) {
            self.queue.0.lock().unwrap().push(key);
            self.queue.1.notify_one();
        }
        None
    }
}

/// Takes the most recently requested cover first, so what scrolls into view loads first.
fn worker(queue: Queue, tx: Sender<(Key, Option<ColorImage>)>, ctx: Context, addr: String, disk: Option<PathBuf>) {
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
        let img = load(&key.0, &addr, key.1, disk.as_deref());
        if tx.send((key, img)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// Loads a thumbnail: from the disk cache, else decoded and downscaled from the source (and cached for next time).
fn load(cover: &Cover, addr: &str, size: u32, disk: Option<&Path>) -> Option<ColorImage> {
    let cached = disk.map(|d| d.join(format!("{:016x}.jpg", cache_key(cover, size))));
    if let Some(img) = cached.as_ref().and_then(|p| image::open(p).ok()) {
        return Some(to_color(&img));
    }
    let bytes = cover
        .file
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .or_else(|| binary(addr, "readpicture", &cover.track))
        .or_else(|| binary(addr, "albumart", &cover.track))?;
    let thumb = image::load_from_memory(&bytes).ok()?.thumbnail(size, size);
    if let Some(p) = cached {
        // Write-then-rename so a crash never leaves a half-written file behind.
        let tmp = p.with_extension("tmp");
        let _ = std::fs::create_dir_all(p.parent()?);
        if thumb.to_rgb8().save_with_format(&tmp, image::ImageFormat::Jpeg).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
    Some(to_color(&thumb))
}

/// Converts a decoded image to the format egui uploads as a texture.
fn to_color(img: &image::DynamicImage) -> ColorImage {
    let rgba = img.to_rgba8();
    ColorImage::from_rgba_unmultiplied([rgba.width() as _, rgba.height() as _], rgba.as_raw())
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
