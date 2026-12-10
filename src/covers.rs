//! Background cover loading: decode + downscale off the UI thread, cache GPU textures.
//! Thumbnails are also cached on disk (`~/.cache/mpdgrid/covers`), keyed by track, its mtime and size.
//! Source order: image file in the album directory, then art embedded in the track (via MPD `readpicture`), then MPD `albumart`.

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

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

/// Gets the picture embedded in a track (by its file in the library) from the player.
pub type Art = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// The cover cache the pages draw from: textures in memory, thumbnails on disk, and a pool of loader threads.
pub struct Covers {
    art: Art,
    disk: Option<PathBuf>,
    cache: HashMap<Key, Option<TextureHandle>>, // None = failed to load
    pending: HashSet<Key>,
    queue: Queue,
    started: bool,
    tx: Sender<(Key, Option<ColorImage>)>,
    rx: Receiver<(Key, Option<ColorImage>)>,
}

impl Covers {
    /// Makes an empty cache; `art` is for covers that are embedded in the music files.
    pub fn new(art: Art) -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            art,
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
                let (q, tx, ctx, art, disk) =
                    (self.queue.clone(), self.tx.clone(), ctx.clone(), self.art.clone(), self.disk.clone());
                std::thread::spawn(move || worker(q, tx, ctx, art, disk));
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
fn worker(queue: Queue, tx: Sender<(Key, Option<ColorImage>)>, ctx: Context, art: Art, disk: Option<PathBuf>) {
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
        let img = load(&key.0, &art, key.1, disk.as_deref());
        if tx.send((key, img)).is_err() {
            return;
        }
        ctx.request_repaint();
    }
}

/// Loads a thumbnail: from the disk cache, else decoded and downscaled from the source (and cached for next time).
fn load(cover: &Cover, art: &Art, size: u32, disk: Option<&Path>) -> Option<ColorImage> {
    let cached = disk.map(|d| thumbnail(d, cover, size));
    if let Some(img) = cached.as_ref().and_then(|p| image::open(p).ok()) {
        return Some(to_color(&img));
    }
    let bytes = cover.file.as_ref().and_then(|p| std::fs::read(p).ok()).or_else(|| art(&cover.track))?;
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

/// Where the thumbnail of a cover is kept.
fn thumbnail(disk: &Path, cover: &Cover, size: u32) -> PathBuf {
    disk.join(format!("{:016x}.jpg", cache_key(cover, size)))
}

/// The cover as an image file, for the desktop: the album folder's picture, else a thumbnail (made now if need be).
pub fn file(cover: &Cover, art: &Art) -> Option<PathBuf> {
    if let Some(file) = &cover.file {
        return Some(file.clone());
    }
    let disk = crate::config::dirs()?.cache.join("covers");
    let path = thumbnail(&disk, cover, 1024);
    if !path.exists() {
        load(cover, art, 1024, Some(&disk))?;
    }
    path.exists().then_some(path)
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
