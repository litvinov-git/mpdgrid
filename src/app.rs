//! `Player`: the one object QML sees. It holds what the worker threads publish, as properties, and what the UI can
//! ask for, as slots. Everything visual is in `Main.qml`.

use crate::{
    backend::{self, Cmd},
    config::Config,
    covers::{Cover, Covers},
    details,
    library::{self, Album, Sort},
    state::{self, State, View},
};
use mpd::Song;
use qtbridge::{QmlObject, qobject};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::{cell::RefCell, rc::Rc, sync::Arc, sync::mpsc::Sender};

/// The user interface, built into the binary.
pub const QML: &[u8] = include_bytes!("Main.qml");

/// The state behind the window.
#[derive(Default)]
pub struct Player {
    // Read by QML. Each has a `*_changed` signal.
    albums: Value,
    queue: Value,
    status: Value,
    playlists: Vec<String>,
    error: String,
    /// Goes up when a thumbnail has been written, so QML asks for it again.
    covers_ready: i32,
    /// Constants from the config and the saved state.
    setup: Value,

    pub library: Arc<Vec<Album>>,
    pub songs: Vec<Song>,
    pub covers: Option<Covers>,
    tx: Option<Sender<Cmd>>,
    saved: State,
    remember_zoom: bool,
}

impl Player {
    /// Makes the object QML talks to and starts the worker threads that feed it.
    pub fn start(cfg: Config) -> Rc<RefCell<Self>> {
        let saved = state::load();
        // A configured scale wins; otherwise the last one used (and keep remembering it).
        let zoom = cfg.ui_scale.or(saved.ui_scale).unwrap_or(1.0).clamp(0.5, 4.0);
        let k = &cfg.keys;
        let setup = json!({
            "zoom": zoom,
            "single": saved.view == Some(View::Single),
            "npScale": cfg.now_playing_scale,
            "keys": {
                "search": k.search, "sort": k.sort, "help": k.help, "view": k.view, "options": k.options,
                "up": k.up, "down": k.down, "left": k.left, "right": k.right,
            },
        });
        let player = Rc::new(RefCell::new(Player {
            albums: json!([]),
            queue: json!([]),
            status: json!({ "playing": -1, "active": false, "elapsed": 0, "duration": 0 }),
            setup,
            saved,
            remember_zoom: cfg.ui_scale.is_none(),
            ..Default::default()
        }));
        Player::attach_qobject(&player);
        {
            let mut p = player.borrow_mut();
            p.covers = Some(Covers::new(cfg.mpd_addr.clone(), Arc::new(p.get_thread_handle())));
            p.tx = Some(backend::spawn(cfg, p.get_thread_handle()));
        }
        player
    }

    /// New library, from the worker.
    pub fn set_library(&mut self, albums: Vec<Album>) {
        self.albums = albums
            .iter()
            .map(|a| json!({ "dir": a.dir, "name": a.name, "artist": a.artist, "year": a.year }))
            .collect();
        self.library = Arc::new(albums);
        self.albums_changed();
        self.set_error(String::new());
    }

    /// New queue, from the worker.
    pub fn set_queue(&mut self, songs: Vec<Song>) {
        self.queue = songs
            .iter()
            .map(|s| {
                json!({
                    "file": s.file,
                    "dir": folder(&s.file),
                    "title": details::title(s),
                    "artist": s.artist,
                    "album": tag(s, "Album"),
                    "length": s.duration.map_or(String::new(), |d| details::fmt_time(d.as_secs_f64())),
                })
            })
            .collect();
        self.songs = songs;
        self.queue_changed();
    }

    /// What the player is doing, from the worker.
    pub fn set_status(&mut self, status: Value) {
        if self.status != status {
            self.status = status;
            self.status_changed();
        }
    }

    /// The names of the stored playlists, from the worker.
    pub fn set_playlists(&mut self, names: Vec<String>) {
        self.playlists = names;
        self.playlists_changed();
    }

    /// Why there is no connection; empty when there is one.
    pub fn set_error(&mut self, error: String) {
        if self.error != error {
            self.error = error;
            self.error_changed();
        }
    }

    /// A thumbnail is on disk (or could not be made).
    pub fn cover_ready(&mut self) {
        self.covers_ready += 1;
        self.covers_changed();
    }

    fn send(&self, cmd: Cmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(cmd);
        }
    }

    /// The files an album folder or a song file stands for.
    fn files(&self, path: &str) -> Vec<String> {
        self.library.iter().find(|a| a.dir == path).map_or_else(|| vec![path.to_string()], |a| a.files.clone())
    }

    /// The cover of an album folder or a song file.
    fn cover_of(&self, path: &str) -> Cover {
        let dir = folder(path);
        match self.library.iter().find(|a| a.dir == path).or_else(|| self.library.iter().find(|a| a.dir == dir)) {
            Some(a) => a.cover.clone(),
            None => {
                let stamp = self.songs.iter().find(|s| s.file == path).and_then(|s| s.last_mod.clone());
                Cover { file: None, track: path.to_string(), stamp: stamp.unwrap_or_default() }
            }
        }
    }
}

#[qobject(NoQmlElement, ConvertToCamelCase)]
impl Player {
    qproperty!("albums", Member = albums, Notify = albums_changed);
    qproperty!("queue", Member = queue, Notify = queue_changed);
    qproperty!("status", Member = status, Notify = status_changed);
    qproperty!("playlists", Member = playlists, Notify = playlists_changed);
    qproperty!("error", Member = error, Notify = error_changed);
    qproperty!("coversReady", Member = covers_ready, Notify = covers_changed);
    qproperty!("setup", Member = setup, Notify = setup_changed);

    #[qsignal]
    fn albums_changed(&mut self);
    #[qsignal]
    fn queue_changed(&mut self);
    #[qsignal]
    fn status_changed(&mut self);
    #[qsignal]
    fn playlists_changed(&mut self);
    #[qsignal]
    fn error_changed(&mut self);
    #[qsignal]
    fn covers_changed(&mut self);
    #[qsignal]
    fn setup_changed(&mut self);

    /// The albums to show, as indices into `albums`: sorted, or the matches of a search, best first.
    #[qslot]
    fn grid(&self, sort: String, reverse: bool, seed: i32, query: String) -> Vec<i32> {
        let all: Vec<&Album> = if query.trim().is_empty() {
            let mut all: Vec<&Album> = self.library.iter().collect();
            let sort = sort.chars().next().and_then(Sort::from_key).unwrap_or(Sort::Artist);
            sort.apply(&mut all, reverse, seed as u64);
            all
        } else {
            library::search(&self.library, &query)
        };
        // Both are references into the library, so the address says which album it is.
        all.iter().filter_map(|a| self.library.iter().position(|b| std::ptr::eq(*a, b)).map(|i| i as i32)).collect()
    }

    /// The queue positions to show: all of them, or the matches of a search, best first.
    #[qslot]
    fn matches(&self, query: String) -> Vec<i32> {
        if query.trim().is_empty() {
            return (0..self.songs.len() as i32).collect();
        }
        let haystack = |s: &Song| {
            let artist = s.artist.as_deref().unwrap_or("");
            format!("{} {artist} {}", s.title.as_deref().unwrap_or(&s.file), tag(s, "Album")).to_lowercase()
        };
        library::fuzzy(self.songs.iter().map(haystack), &query).into_iter().map(|i| i as i32).collect()
    }

    /// The URL of the thumbnail of an album folder or song file, `size` pixels wide; empty until it is loaded.
    #[qslot]
    fn cover(&mut self, path: String, size: i32) -> String {
        if path.is_empty() {
            return String::new();
        }
        let cover = self.cover_of(&path);
        let file = self.covers.as_mut().and_then(|c| c.get(&cover, size as u32));
        file.map_or(String::new(), |f| format!("file://{}", f.display()))
    }

    /// The heading and the labelled details of an album folder or song file.
    #[qslot]
    fn details(&self, path: String) -> Value {
        details::item(&path, &self.library, &self.songs)
    }

    #[qslot]
    fn play_album(&self, dir: String) {
        self.send(Cmd::PlayAlbum(self.files(&dir)));
    }

    #[qslot]
    fn play_pos(&self, position: i32) {
        self.send(Cmd::PlayPos(position as u32));
    }

    #[qslot]
    fn toggle(&self) {
        self.send(Cmd::Toggle);
    }

    #[qslot]
    fn next(&self) {
        self.send(Cmd::Next);
    }

    #[qslot]
    fn previous(&self) {
        self.send(Cmd::Prev);
    }

    #[qslot]
    fn seek(&self, seconds: f64) {
        self.send(Cmd::Seek(seconds));
    }

    /// Adds an album or a song to the end of the queue.
    #[qslot]
    fn enqueue(&self, path: String) {
        self.send(Cmd::Queue(self.files(&path)));
    }

    /// Adds an album or a song to a stored playlist, which is made if it does not exist.
    #[qslot]
    fn add_to_playlist(&self, name: String, path: String) {
        self.send(Cmd::Playlist(name, self.files(&path)));
    }

    /// Reorders MPD's queue: "n" by disc and track number, "r" at random, "f" flipped. False for another letter.
    /// The song that is playing keeps playing.
    #[qslot]
    fn reorder(&self, letter: String) -> bool {
        let number = |s: &Song, name: &str| tag(s, name).split('/').next().unwrap_or("").trim().parse().unwrap_or(0u32);
        let mut songs: Vec<&Song> = self.songs.iter().collect();
        match letter.as_str() {
            "n" => songs.sort_by_key(|s| (number(s, "Disc"), number(s, "Track"), s.file.clone())),
            "r" => {
                let seed = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos() as u64);
                songs.sort_by_cached_key(|s| {
                    let mut h = DefaultHasher::new();
                    (seed, s.place.map(|p| p.id.0)).hash(&mut h);
                    h.finish()
                });
                // What plays now stays first; the others follow in the shuffled order.
                let playing = self.status["playing"].as_u64().and_then(|p| self.songs.get(p as usize));
                if let Some(i) = playing.and_then(|now| songs.iter().position(|s| s.place == now.place)) {
                    let now = songs.remove(i);
                    songs.insert(0, now);
                }
            }
            "f" => songs.reverse(),
            _ => return false,
        }
        self.send(Cmd::Order(songs.iter().filter_map(|s| s.place.map(|p| p.id.0)).collect()));
        true
    }

    /// Remembers the view and the scale for the next start.
    #[qslot]
    fn save(&mut self, single: bool, zoom: f64) {
        self.saved.view = Some(if single { View::Single } else { View::Split });
        if self.remember_zoom {
            self.saved.ui_scale = Some(zoom as f32);
        }
        state::save(&self.saved);
    }
}

/// The folder of a file in the library ("" at its root).
fn folder(file: &str) -> String {
    Path::new(file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

/// The value of a tag of a song, or "".
fn tag<'a>(s: &'a Song, name: &str) -> &'a str {
    s.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.as_str())
}
