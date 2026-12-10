//! Background cover loading: decode + downscale off the UI thread, keep the images in memory.
//! Thumbnails are also cached on disk (`~/.cache/mpdgrid/covers`), keyed by track, its mtime and size.
//! Source order: image file in the album directory, then art embedded in the track (via MPD `readpicture`), then MPD `albumart`.

use crate::{library::Album, ui::MainWindow};
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};
use std::cell::RefCell;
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

/// The cover cache the window draws from: images in memory, thumbnails on disk, and a pool of loader threads.
pub struct Covers {
    addr: String,
    disk: PathBuf,
    library: Arc<Vec<Album>>,
    /// Empty while loading, and for good if it failed.
    cache: HashMap<Key, Image>,
    queue: Queue,
    ui: slint::Weak<MainWindow>,
    started: bool,
}

thread_local! {
    /// On the UI thread, apart from the app: the window asks for covers while the app is busy changing it.
    static COVERS: RefCell<Option<Covers>> = const { RefCell::new(None) };
}

/// Puts the cache on the UI thread.
pub fn install(covers: Covers) {
    COVERS.with(|c| *c.borrow_mut() = Some(covers));
}

/// Runs `f` on the cache. Must be called on the UI thread.
pub fn with<R>(f: impl FnOnce(&mut Covers) -> R) -> Option<R> {
    COVERS.with(|c| c.borrow_mut().as_mut().map(f))
}

impl Covers {
    /// Makes an empty cache; `addr` is MPD's address, for covers that are embedded in the music files.
    pub fn new(addr: String, ui: slint::Weak<MainWindow>) -> Self {
        let disk = crate::config::cache_dir().join("covers");
        let (library, cache, queue) = Default::default();
        Self { addr, disk, library, cache, queue, ui, started: false }
    }

    pub fn set_library(&mut self, library: Arc<Vec<Album>>) {
        self.library = library;
    }

    /// The cover of an album folder or song file, `size` pixels at most. A thumbnail already on disk is read at once,
    /// so a search never shows empty squares; making one is left to the workers, and until then the image is empty.
    pub fn get(&mut self, path: &str, size: u32) -> Image {
        if path.is_empty() {
            return Image::default();
        }
        let dir = Path::new(path).parent().and_then(|p| p.to_str()).unwrap_or_default();
        let album = self.library.iter().find(|a| a.dir == path).or_else(|| self.library.iter().find(|a| a.dir == dir));
        let cover = match album {
            Some(a) => a.cover.clone(),
            None => Cover { file: None, track: path.to_string(), stamp: String::new() },
        };
        let key = (cover, size);
        if let Some(image) = self.cache.get(&key) {
            return image.clone();
        }
        if let Ok(thumb) = image::open(thumbnail(&self.disk, &key.0, size)) {
            let image = Image::from_rgb8(pixels(&thumb));
            self.cache.insert(key, image.clone());
            return image;
        }
        self.cache.insert(key.clone(), Image::default());
        if !self.started {
            self.started = true;
            for _ in 0..WORKERS {
                let (q, ui, addr, disk) = (self.queue.clone(), self.ui.clone(), self.addr.clone(), self.disk.clone());
                std::thread::spawn(move || worker(q, ui, addr, disk));
            }
        }
        self.queue.0.lock().unwrap().push(key);
        self.queue.1.notify_one();
        Image::default()
    }
}

/// Takes the most recently requested cover first, so what scrolls into view loads first.
fn worker(queue: Queue, ui: slint::Weak<MainWindow>, addr: String, disk: PathBuf) {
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
        let Some(pixels) = load(&key.0, &addr, key.1, &disk) else { continue };
        let delivered = ui.upgrade_in_event_loop(move |window| {
            with(|c| c.cache.insert(key, Image::from_rgb8(pixels)));
            window.set_covers_ready(window.get_covers_ready() + 1);
        });
        if delivered.is_err() {
            return;
        }
    }
}

/// Where the thumbnail of a cover is kept.
fn thumbnail(disk: &Path, cover: &Cover, size: u32) -> PathBuf {
    disk.join(format!("{:016x}.jpg", cache_key(cover, size)))
}

/// Makes a thumbnail: decodes and downscales the source, and writes it to the disk cache.
fn load(cover: &Cover, addr: &str, size: u32, disk: &Path) -> Option<SharedPixelBuffer<Rgb8Pixel>> {
    let file = thumbnail(disk, cover, size);
    let bytes = cover
        .file
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .or_else(|| binary(addr, "readpicture", &cover.track))
        .or_else(|| binary(addr, "albumart", &cover.track))?;
    let thumb = image::load_from_memory(&bytes).ok()?.thumbnail(size, size);
    // Write-then-rename so a crash never leaves a half-written file behind.
    let tmp = file.with_extension("tmp");
    let _ = std::fs::create_dir_all(disk);
    if thumb.to_rgb8().save_with_format(&tmp, image::ImageFormat::Jpeg).is_ok() {
        let _ = std::fs::rename(&tmp, &file);
    }
    Some(pixels(&thumb))
}

/// Converts a decoded image to the pixels Slint draws.
fn pixels(image: &image::DynamicImage) -> SharedPixelBuffer<Rgb8Pixel> {
    let rgb = image.to_rgb8();
    SharedPixelBuffer::clone_from_slice(rgb.as_raw(), rgb.width(), rgb.height())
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
