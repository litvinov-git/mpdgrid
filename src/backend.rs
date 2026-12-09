//! MPD connection on a worker thread. The UI reads `Shared` and sends `Cmd`s.

use crate::{config::Config, library::{self, Album}};
use mpd::{Client, Song, State, Status};
use std::sync::{Arc, Mutex, mpsc::{self, RecvTimeoutError, Receiver, Sender}};
use std::{thread, time::Duration};

pub enum Cmd {
    PlayAlbum(Vec<String>),
    PlayPos(u32),
    Toggle,
    Next,
    Prev,
    Seek(f64),
}

#[derive(Default)]
pub struct Shared {
    pub albums: Arc<Vec<Album>>,
    pub queue: Vec<Song>,
    pub status: Option<Status>,
    pub error: Option<String>,
}

pub struct Backend {
    pub shared: Arc<Mutex<Shared>>,
    tx: Sender<Cmd>,
}

impl Backend {
    pub fn spawn(cfg: Config, ctx: egui::Context) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let (tx, rx) = mpsc::channel();
        let s = shared.clone();
        thread::spawn(move || loop {
            match session(&cfg, &s, &rx, &ctx) {
                Ok(()) => break, // UI is gone
                Err(e) => {
                    s.lock().unwrap().error = Some(format!("{}: {e}", cfg.mpd_addr));
                    ctx.request_repaint();
                    thread::sleep(Duration::from_secs(2));
                }
            }
        });
        Self { shared, tx }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }
}

fn session(cfg: &Config, shared: &Mutex<Shared>, rx: &Receiver<Cmd>, ctx: &egui::Context) -> mpd::error::Result<()> {
    let mut c = Client::connect(cfg.mpd_addr.as_str())?;
    let albums = library::load(&mut c, &cfg.music_dir)?;
    {
        let mut s = shared.lock().unwrap();
        s.albums = Arc::new(albums);
        s.error = None;
    }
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
            Ok(cmd) => run(&mut c, cmd)?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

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
    }
}
