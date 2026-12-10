//! MPD connection on a worker thread. It takes `Cmd`s and publishes what it reads to the `App` on the UI thread.

use crate::{
    app::{self, App},
    config::Config,
    library,
    ui::MainWindow,
};
use mpd::{Client, State};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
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

/// The worker's way to the UI thread.
type Ui = slint::Weak<MainWindow>;

/// Runs `f` on the app, on the UI thread. False once the window is gone.
fn publish(ui: &Ui, f: impl FnOnce(&mut App) + Send + 'static) -> bool {
    ui.upgrade_in_event_loop(move |_| {
        app::with(f);
    })
    .is_ok()
}

/// Starts the worker thread. It connects, and reconnects after an error. Returns the channel commands go through.
pub fn spawn(cfg: Config, ui: Ui) -> Sender<Cmd> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        // An error is retried; `Ok` means the UI is gone.
        while let Err(e) = session(&cfg, &ui, &rx) {
            let message = format!("{}: {e}", cfg.mpd_addr);
            publish(&ui, move |a| a.set_error(message));
            thread::sleep(Duration::from_secs(2));
        }
    });
    tx
}

/// One connection's life: load the library, then poll the status and the queue and run commands until an error.
/// Only what changed is published, so an idle player causes no redraws.
fn session(cfg: &Config, ui: &Ui, rx: &Receiver<Cmd>) -> mpd::error::Result<()> {
    let mut c = Client::connect(cfg.mpd_addr.as_str())?;
    let albums = library::load(&mut c, &cfg.music_dir)?;
    publish(ui, move |a| a.set_library(albums));
    refresh_playlists(&mut c, ui);
    let mut version = None;
    let mut seen = None;
    loop {
        // Poll first so the first status is there right after connecting, not 300 ms later.
        let status = c.status()?;
        if version != Some(status.queue_version) {
            version = Some(status.queue_version);
            let queue = c.queue()?;
            publish(ui, move |a| a.set_queue(queue));
            seen = None;
        }
        let now = (status.state == State::Play, status.song, status.elapsed, status.duration);
        if seen != Some(now) {
            seen = Some(now);
            publish(ui, move |a| a.set_status(&status));
        }

        match rx.recv_timeout(Duration::from_millis(300)) {
            Ok(cmd) => {
                let playlist = matches!(cmd, Cmd::Playlist(..));
                run(&mut c, cmd)?;
                if playlist {
                    refresh_playlists(&mut c, ui);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// Reads the names of the stored playlists (kept as they are if MPD does not answer).
fn refresh_playlists(c: &mut Client, ui: &Ui) {
    if let Ok(list) = c.playlists() {
        let mut names: Vec<String> = list.into_iter().map(|p| p.name).collect();
        names.sort_by_key(|n| n.to_lowercase());
        publish(ui, move |a| a.set_playlists(names));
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
