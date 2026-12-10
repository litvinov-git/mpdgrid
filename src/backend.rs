//! MPD connection on a worker thread. The UI reads `Shared` and sends `Cmd`s.

use crate::{
    config::Config,
    library::{self, Album},
};
use mpd::{Client, Song, State, Status};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, RecvTimeoutError, Sender},
};
use std::{thread, time::Duration};

/// A request from the UI to the player. The worker thread carries them out in the order they were sent.
pub enum Cmd {
    PlayAlbum(Vec<String>),
    PlayPos(u32),
    Toggle,
    Next,
    Prev,
    Seek(f64),
    /// Add songs to the end of the queue.
    Queue(Vec<String>),
    /// Add songs to a stored playlist (made if it does not exist).
    Playlist(String, Vec<String>),
    /// Put the queue in this order, given as song ids; the song that is playing keeps playing.
    Order(Vec<u32>),
}

/// What the worker thread publishes for the UI to read every frame.
#[derive(Default)]
pub struct Shared {
    pub albums: Arc<Vec<Album>>,
    pub queue: Vec<Song>,
    /// The names of the stored playlists.
    pub playlists: Vec<String>,
    pub status: Option<Status>,
    pub error: Option<String>,
}

/// The connection to MPD: a worker thread, the state it publishes, and the channel commands go through.
pub struct Backend {
    pub shared: Arc<Mutex<Shared>>,
    tx: Sender<Cmd>,
}

impl Backend {
    /// Starts the worker thread. It connects, reconnects after an error, and asks for a repaint whenever the state changes.
    pub fn spawn(cfg: Config, ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = mpsc::channel();
        let s = shared.clone();
        thread::spawn(move || {
            loop {
                match session(&cfg, &s, &rx, &ctx) {
                    Ok(()) => break, // UI is gone
                    Err(e) => {
                        s.lock().unwrap().error = Some(format!("{}: {e}", cfg.mpd_addr));
                        ctx.request_repaint();
                        thread::sleep(Duration::from_secs(2));
                    }
                }
            }
        });
        Self { shared, tx }
    }

    /// Queues a command for the worker (ignored if the worker is gone).
    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

/// One connection's life: load the library, then poll the status and the queue and run commands until an error.
fn session(cfg: &Config, shared: &Mutex<Shared>, rx: &Receiver<Cmd>, ctx: &egui::Context) -> mpd::error::Result<()> {
    let mut c = Client::connect(cfg.mpd_addr.as_str())?;
    let albums = library::load(&mut c, &cfg.music_dir)?;
    {
        let mut s = shared.lock().unwrap();
        s.albums = Arc::new(albums);
        s.error = None;
    }
    refresh_playlists(&mut c, shared);
    let mut version = None;
    loop {
        // Poll first so the first status is there right after connecting, not 300 ms later.
        let status = c.status()?;
        let queue = if version != Some(status.queue_version) {
            version = Some(status.queue_version);
            Some(c.queue()?)
        } else {
            None
        };
        {
            let mut s = shared.lock().unwrap();
            if let Some(q) = queue {
                s.queue = q;
            }
            s.status = Some(status);
        }
        ctx.request_repaint();

        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(cmd) => {
                let playlist = matches!(cmd, Cmd::Playlist(..));
                run(&mut c, cmd)?;
                if playlist {
                    refresh_playlists(&mut c, shared);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// Reads the names of the stored playlists into the shared state (kept as they are if MPD does not answer).
fn refresh_playlists(c: &mut Client, shared: &Mutex<Shared>) {
    if let Ok(list) = c.playlists() {
        let mut names: Vec<String> = list.into_iter().map(|p| p.name).collect();
        names.sort_by_key(|n| n.to_lowercase());
        shared.lock().unwrap().playlists = names;
    }
}

/// Carries out one command.
fn run(c: &mut Client, cmd: Cmd) -> mpd::error::Result<()> {
    match cmd {
        Cmd::PlayAlbum(files) => {
            c.clear()?;
            for f in &files {
                c.push(library::at(f))?;
            }
            c.play()
        }
        Cmd::PlayPos(pos) => c.switch(pos),
        Cmd::Toggle => match c.status()?.state {
            State::Stop => c.play(),
            _ => c.toggle_pause(),
        },
        Cmd::Next => c.next(),
        Cmd::Prev => c.prev(),
        Cmd::Seek(secs) => c.rewind(secs),
        Cmd::Queue(files) => {
            for f in &files {
                c.push(library::at(f))?;
            }
            Ok(())
        }
        // A refused name (one MPD does not accept) is not a reason to lose the connection.
        Cmd::Playlist(name, files) => {
            for f in &files {
                let _ = c.pl_push(name.as_str(), library::at(f));
            }
            Ok(())
        }
        Cmd::Order(ids) => {
            let mut current: Vec<u32> = c.queue()?.iter().filter_map(|s| s.place.map(|p| p.id.0)).collect();
            for (to, id) in ids.iter().enumerate() {
                if let Some(from) = current.iter().position(|c| c == id).filter(|from| *from != to) {
                    c.shift(mpd::Id(*id), to)?;
                    let moved = current.remove(from);
                    current.insert(to, moved);
                }
            }
            Ok(())
        }
    }
}
