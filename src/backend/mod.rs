//! The player behind the UI, on a worker thread. The UI reads `Shared` and sends `Cmd`s; which player that is, only
//! this module knows. To add another one, implement `Source` and pick it in `connect` and `art`.

mod mpd;

use crate::{
    config::Config,
    covers::Art,
    library::Album,
    mpris::Media,
    player::{Cmd, Status, Track},
};
use std::sync::{
    Arc, Mutex,
    mpsc::{self, Receiver, RecvTimeoutError, Sender},
};
use std::{thread, time::Duration};

/// What a `Source` returns: any of its errors means the connection is to be made again.
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// A connection to a player.
pub trait Source {
    /// Every album of the library.
    fn library(&mut self) -> Result<Vec<Album>>;
    /// The names of the stored playlists.
    fn playlists(&mut self) -> Result<Vec<String>>;
    /// What is playing, and how far along it is.
    fn status(&mut self) -> Result<Status>;
    /// The songs queued up, in play order.
    fn queue(&mut self) -> Result<Vec<Track>>;
    /// Carries out one command.
    fn run(&mut self, cmd: Cmd) -> Result<()>;
}

/// Connects to the configured player.
fn connect(cfg: &Config) -> Result<Box<dyn Source>> {
    Ok(Box::new(mpd::Mpd::connect(cfg)?))
}

/// How to get the picture embedded in a track of the configured player.
pub fn art(cfg: &Config) -> Art {
    mpd::art(cfg.mpd_addr.clone())
}

/// What the worker thread publishes for the UI to read every frame.
#[derive(Default)]
pub struct Shared {
    /// The library, shared so that a frame does not copy it.
    pub albums: Arc<Vec<Album>>,
    pub queue: Vec<Track>,
    /// The names of the stored playlists.
    pub playlists: Vec<String>,
    pub status: Option<Status>,
    /// Why there is no connection, while there is none.
    pub error: Option<String>,
}

/// The worker thread as the UI sees it: the state it publishes, and the channel commands go through.
pub struct Backend {
    pub shared: Arc<Mutex<Shared>>,
    tx: Sender<Cmd>,
}

impl Backend {
    /// Starts the worker thread. It connects, reconnects after an error, serves the desktop's media controls, and asks
    /// for a repaint whenever the state changes.
    pub fn spawn(cfg: Config, ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = mpsc::channel();
        let (s, wake) = (shared.clone(), tx.clone());
        thread::spawn(move || {
            // The media keys are served here and not by the UI, which gets no frames while its window is hidden.
            let mut media = Media::start(wake, art(&cfg));
            loop {
                let Err(e) = session(&cfg, &s, &rx, &ctx, &mut media) else { break };
                let message = Some(format!("{}: {e}", cfg.mpd_addr));
                let changed = {
                    let mut s = s.lock().unwrap();
                    let changed = s.error != message;
                    s.error = message;
                    changed
                };
                if changed {
                    ctx.request_repaint();
                }
                media.gone();
                thread::sleep(Duration::from_secs(2));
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
/// The UI is only woken when something changed, so a paused player costs no redraws.
fn session(
    cfg: &Config,
    shared: &Mutex<Shared>,
    rx: &Receiver<Cmd>,
    ctx: &egui::Context,
    media: &mut Media,
) -> Result<()> {
    let mut source = connect(cfg)?;
    let albums = Arc::new(source.library()?);
    {
        let mut s = shared.lock().unwrap();
        s.albums = albums.clone();
        s.error = None;
    }
    refresh_playlists(source.as_mut(), shared);
    ctx.request_repaint();
    let mut queue = Vec::new();
    let mut seen: Option<Status> = None;
    loop {
        // Poll first so the first status is there right after connecting, not 300 ms later.
        let status = source.status()?;
        if seen.as_ref() != Some(&status) {
            let fresh = seen.as_ref().is_none_or(|s| s.queue_version != status.queue_version);
            if fresh {
                queue = source.queue()?;
            }
            {
                let mut s = shared.lock().unwrap();
                if fresh {
                    s.queue = queue.clone();
                }
                s.status = Some(status.clone());
            }
            ctx.request_repaint();
            seen = Some(status.clone());
        }
        media.update(&status, &queue, &albums);

        let cmd = match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(cmd) => Some(cmd),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        };
        // What the UI asked for, and what the media keys did.
        for cmd in cmd.into_iter().chain(media.commands(&status, &queue)) {
            if let Cmd::Seek(secs) = cmd {
                media.seeked(secs);
            }
            let playlist = matches!(cmd, Cmd::Playlist(..));
            source.run(cmd)?;
            if playlist {
                refresh_playlists(source.as_mut(), shared);
                ctx.request_repaint();
            }
        }
    }
}

/// Reads the names of the stored playlists into the shared state (kept as they are if the player does not answer).
fn refresh_playlists(source: &mut dyn Source, shared: &Mutex<Shared>) {
    if let Ok(names) = source.playlists() {
        shared.lock().unwrap().playlists = names;
    }
}
