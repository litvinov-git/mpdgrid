//! The options of an item (add to a playlist, queue, new playlist) and the pane that shows them: the pane takes the
//! place of Now playing and shows the cover and the details of the album or song, with the options below.

use super::widgets::{GUIDE_TEXT, capitalized, entry, field, guide, list};
use super::{Env, LIST_TEXT, cover_page, fmt_time, heading, text_size};
use crate::{
    backend::Backend,
    covers::{Cover, Covers},
    library::{self, Album},
    player::{Cmd, Track},
};
use egui::{Event, Id, Key, Ui};
use fastframe_ui::Input;

/// What the options of an item can do with it.
pub enum Action {
    /// Add it to the end of the queue.
    Queue,
    /// Add it to a stored playlist.
    AddTo(String),
    /// Make a new stored playlist with it.
    New(String),
}

impl Action {
    /// Carries the action out for the files `target` stands for.
    pub fn run(self, target: &Target, albums: &[Album], backend: &Backend) {
        let files = target.files(albums);
        match self {
            Action::Queue => backend.send(Cmd::Queue(files)),
            Action::AddTo(name) | Action::New(name) => backend.send(Cmd::Playlist(name, files)),
        }
    }
}

/// Which step of the options is showing.
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// Add to, queue or new.
    Menu,
    /// Which playlist to add to.
    Playlists,
    /// The name of the new playlist.
    Name,
}

/// The album or song the options are for.
#[derive(Clone)]
pub enum Target {
    /// An album, by its folder in the library.
    Album(String),
    /// A song, by its file in the library.
    Song(String),
}

impl Target {
    /// The files of the album (in the library's order) or the one song.
    pub fn files(&self, albums: &[Album]) -> Vec<String> {
        match self {
            Target::Album(dir) => albums.iter().find(|a| &a.dir == dir).map(|a| a.files.clone()).unwrap_or_default(),
            Target::Song(file) => vec![file.clone()],
        }
    }
}

/// The options of an item: what to do with it, one step at a time.
pub struct Options {
    pub target: Target,
    stage: Stage,
    name: String,
    /// The name field has just opened and takes the keyboard.
    focus: bool,
}

/// What an event did to the options.
pub enum Step {
    Stay,
    Close,
    Do(Action),
}

impl Options {
    /// Opens the options for `target`, at the first step.
    pub fn new(target: Target) -> Self {
        Self { target, stage: Stage::Menu, name: String::new(), focus: false }
    }

    /// Options are open and no text field is: no key should reach a widget behind them.
    pub fn swallows_keys(&self) -> bool {
        self.stage != Stage::Name
    }

    /// One key event: a letter picks an option, Escape (or the options key) steps back or closes.
    pub fn handle(&mut self, event: &Event, close: &str, playlists: &[String]) -> Step {
        let pressed = |k: Key| matches!(event, Event::Key { key, pressed: true, .. } if *key == k);
        let text = if let Event::Text(t) = event { Some(t.to_lowercase()) } else { None };
        match self.stage {
            Stage::Menu if pressed(Key::Escape) || text.as_deref() == Some(close) => Step::Close,
            Stage::Menu => match text.as_deref() {
                Some("a") => {
                    self.stage = Stage::Playlists;
                    Step::Stay
                }
                Some("q") => Step::Do(Action::Queue),
                Some("n") => {
                    self.stage = Stage::Name;
                    self.focus = true;
                    Step::Stay
                }
                _ => Step::Stay,
            },
            Stage::Playlists if pressed(Key::Escape) || text.as_deref() == Some(close) => {
                self.stage = Stage::Menu;
                Step::Stay
            }
            Stage::Playlists => {
                let index = text.and_then(|t| t.parse::<usize>().ok()).and_then(|d| d.checked_sub(1));
                match index.and_then(|i| playlists.get(i)) {
                    Some(name) => Step::Do(Action::AddTo(name.clone())),
                    None => Step::Stay,
                }
            }
            Stage::Name if pressed(Key::Escape) => {
                self.stage = Stage::Menu;
                self.name.clear();
                Step::Stay
            }
            Stage::Name if pressed(Key::Enter) && !self.name.trim().is_empty() => {
                Step::Do(Action::New(self.name.trim().to_string()))
            }
            Stage::Name => Step::Stay,
        }
    }
}

/// The options of this step as a key guide (or the new playlist's name field). Returns what a click chose.
fn actions(ui: &mut Ui, options: &mut Options, playlists: &[String]) -> Option<Action> {
    let menu = || [("a", "add to"), ("q", "queue"), ("n", "new")].map(|(key, name)| entry(key, name, false));
    match options.stage {
        Stage::Menu => match guide(ui, &menu()) {
            Some(0) => options.stage = Stage::Playlists,
            Some(1) => return Some(Action::Queue),
            Some(2) => {
                options.stage = Stage::Name;
                options.focus = true;
            }
            _ => {}
        },
        Stage::Playlists if playlists.is_empty() => {
            ui.vertical_centered(|ui| ui.label(egui::RichText::new("No playlists yet").size(GUIDE_TEXT).weak()));
        }
        Stage::Playlists => {
            // A playlist's name is shown as it is, not capitalized like the other entries.
            let shown: Vec<_> =
                playlists.iter().take(9).enumerate().map(|(i, p)| ((i + 1).to_string(), p.clone(), false)).collect();
            if let Some(i) = guide(ui, &shown) {
                return Some(Action::AddTo(playlists[i].clone()));
            }
        }
        Stage::Name => {
            let name = Input::new(&mut options.name).placeholder("New playlist name").align(egui::Align::Center);
            field(ui, name, Id::unique("new-playlist"), &mut options.focus);
        }
    }
    None
}

/// What the pane says about the item: its cover, a title and a subtitle, and labelled details.
struct Item {
    cover: Cover,
    title: String,
    subtitle: String,
    details: Vec<(String, String)>,
}

/// A tag's name as shown: `AlbumArtist` is "Album artist", `MUSICBRAINZ_ALBUMID` is "Musicbrainz albumid".
fn label(key: &str) -> String {
    match key.to_lowercase().as_str() {
        "albumartist" => "Album artist".into(),
        "originaldate" => "Original date".into(),
        "format" => "Audio format".into(),
        "realuri" => "Full path".into(),
        other => capitalized(&other.replace('_', " ")),
    }
}

/// Turns tags into rows: nicer names, dates without the empty time, and a tag with several values (several composers,
/// say) as one row. `skip` names the tags that are shown elsewhere (or are MPD's own bookkeeping).
fn rows<'a>(tags: impl Iterator<Item = &'a (String, String)>, skip: &[&str]) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = vec![];
    for (key, value) in tags.filter(|(k, _)| !skip.iter().any(|s| s.eq_ignore_ascii_case(k))) {
        let value = value.trim_end_matches(" 00:00:00");
        let value =
            if key.eq_ignore_ascii_case("added") { value.chars().take(10).collect() } else { value.to_string() };
        match rows.iter_mut().find(|(name, _)| *name == label(key)) {
            Some((_, joined)) => *joined = format!("{joined}, {value}"),
            None => rows.push((label(key), value)),
        }
    }
    rows
}

/// A length in seconds: `3:07`, or `1:12:30` from an hour on.
fn length(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { fmt_time(secs) }
}

/// The details of `target`, from the library and the queue.
fn item(target: &Target, albums: &[Album], queue: &[Track]) -> Item {
    match target {
        Target::Album(dir) => match albums.iter().find(|a| &a.dir == dir) {
            Some(a) => {
                let mut details = vec![("Artist".to_string(), a.artist.clone())];
                // MPD's own fields (the length of one song, when it was added) are not about the album.
                details.extend(rows(a.tags.iter(), &["Duration", "Added"]));
                details.extend([
                    ("Songs".to_string(), a.files.len().to_string()),
                    ("Length".to_string(), length(a.length)),
                    ("Added".to_string(), a.added.chars().take(10).collect()),
                    ("Path".to_string(), a.dir.clone()),
                ]);
                Item { cover: a.cover.clone(), title: a.name.clone(), subtitle: a.artist.clone(), details }
            }
            None => Item {
                cover: Cover { file: None, track: String::new(), stamp: String::new() },
                title: dir.clone(),
                subtitle: String::new(),
                details: vec![],
            },
        },
        Target::Song(file) => {
            let song = queue.iter().enumerate().find(|(_, s)| &s.file == file);
            // A song that has left the queue is known by its file alone.
            let alone = Track { file: file.clone(), ..Default::default() };
            let known = song.map_or(&alone, |(_, s)| s);
            let cover = library::cover_of(albums, known);
            let title = known.name().to_string();
            let mut details = vec![];
            if let Some((position, s)) = song {
                // Every tag the file has (the title and the artist are the heading), then what MPD knows about it.
                details.extend(rows(s.tags.iter(), &["Title", "Duration", "Time"]));
                details.push(("Length".to_string(), s.duration.map_or(String::new(), |d| length(d.as_secs_f64()))));
                details.push(("Modified".to_string(), s.modified.chars().take(10).collect()));
                details.push(("In the queue".to_string(), format!("{} of {}", position + 1, queue.len())));
            }
            details.push(("Path".to_string(), file.clone()));
            Item { cover, title, subtitle: song.and_then(|(_, s)| s.artist.clone()).unwrap_or_default(), details }
        }
    }
}

/// Draws the pane over the whole `ui`, laid out like Now playing (the cover and the heading are the same size). Returns what a
/// click on an option chose.
pub fn show(ui: &mut Ui, options: &mut Options, env: &Env, covers: &mut Covers) -> Option<Action> {
    let item = item(&options.target, env.albums, env.queue);
    let mut chosen = None;
    cover_page(ui, &item.cover, covers, |ui, _| chosen = details(ui, &item, options, env));
    chosen
}

/// The heading, the options and, under them, the details as a list.
fn details(ui: &mut Ui, item: &Item, options: &mut Options, env: &Env) -> Option<Action> {
    let size = text_size(ui, env.np_scale);
    heading(ui, size, &item.title, &item.subtitle);
    ui.add_space(size * 0.3);
    let chosen = actions(ui, options, env.playlists);
    ui.add_space(size * 0.3);
    list(ui, &item.details, size * LIST_TEXT, false);
    chosen
}
