//! The options of an item (add to a playlist, queue, new playlist) and the pane that shows them: the pane takes the
//! place of Now playing and shows the cover and the details of the album or song, with the options below.

use super::tiles::{TILE_H, TILE_W, tiles_in};
use super::{Env, draw_cover, fmt_time};
use crate::{
    backend::{Backend, Cmd},
    covers::{Cover, Covers},
    library::Album,
};
use egui::{Event, Id, Key, Rect, RichText, Ui, UiBuilder, vec2};
use fastframe_ui::{DescriptionList, Input, Size, input_styles};
use mpd::Song;
use std::path::Path;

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

/// The options, centred in `rect`. Returns what a click chose.
pub fn buttons(ui: &mut Ui, rect: Rect, options: &mut Options, playlists: &[String]) -> Option<Action> {
    let inner = rect.shrink(8.0);
    let tile = |key: &str, name: &str| (key.to_string(), name.to_string(), false);
    match options.stage {
        Stage::Menu => match tiles_in(ui, inner, &[tile("a", "Add to"), tile("q", "Queue"), tile("n", "New")], false) {
            Some(0) => options.stage = Stage::Playlists,
            Some(1) => return Some(Action::Queue),
            Some(2) => {
                options.stage = Stage::Name;
                options.focus = true;
            }
            _ => {}
        },
        Stage::Playlists => {
            let rows = (inner.height() / TILE_H).floor().max(1.0) as usize;
            let cols = ((inner.width() / TILE_W).floor() as usize).max(1);
            let shown: Vec<_> = playlists
                .iter()
                .take(9.min(rows * cols))
                .enumerate()
                .map(|(i, p)| ((i + 1).to_string(), p.clone(), false))
                .collect();
            if shown.is_empty() {
                let (font, color) = (egui::TextStyle::Body.resolve(ui.style()), ui.visuals().weak_text_color());
                ui.painter().text(inner.center(), egui::Align2::CENTER_CENTER, "No playlists yet", font, color);
            } else if let Some(i) = tiles_in(ui, inner, &shown, false) {
                return Some(Action::AddTo(playlists[i].clone()));
            }
        }
        Stage::Name => {
            let id = Id::unique("new-playlist");
            let field = Rect::from_center_size(inner.center(), vec2(inner.width(), TILE_H));
            let mut child = ui.new_child(UiBuilder::new().max_rect(field));
            Input::new(&mut options.name)
                .id(id)
                .style(&input_styles::Inline)
                .placeholder("Playlist name")
                .width(field.width())
                .show(&mut child);
            if std::mem::take(&mut options.focus) {
                Input::focus(ui.ctx(), id);
            }
        }
    }
    None
}

/// What the pane says about the item: its cover, a title and a subtitle, and labelled details.
struct Item {
    cover: Cover,
    title: String,
    subtitle: String,
    details: Vec<(&'static str, String)>,
}

/// The value of a tag of a song, ignoring the case of the tag name.
fn tag<'a>(song: &'a Song, key: &str) -> Option<&'a str> {
    song.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
}

/// The details of `target`, from the library and the queue.
fn item(target: &Target, albums: &[Album], queue: &[Song]) -> Item {
    match target {
        Target::Album(dir) => match albums.iter().find(|a| &a.dir == dir) {
            Some(a) => Item {
                cover: a.cover.clone(),
                title: a.name.clone(),
                subtitle: a.artist.clone(),
                details: vec![
                    ("Year", a.year.clone()),
                    ("Songs", a.files.len().to_string()),
                    ("Added", a.added.chars().take(10).collect()),
                    ("Folder", a.dir.clone()),
                ],
            },
            None => Item {
                cover: Cover { file: None, track: String::new(), stamp: String::new() },
                title: dir.clone(),
                subtitle: String::new(),
                details: vec![],
            },
        },
        Target::Song(file) => {
            let song = queue.iter().find(|s| &s.file == file);
            let dir = Path::new(file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let cover = albums.iter().find(|a| a.dir == dir).map(|a| a.cover.clone()).unwrap_or(Cover {
                file: None,
                track: file.clone(),
                stamp: song.and_then(|s| s.last_mod.clone()).unwrap_or_default(),
            });
            let title = song
                .and_then(|s| s.title.clone())
                .unwrap_or_else(|| file.rsplit('/').next().unwrap_or(file).to_string());
            let mut details = vec![];
            if let Some(s) = song {
                let number = match (tag(s, "Track"), tag(s, "Disc")) {
                    (Some(t), Some(d)) => format!("{t} (disc {d})"),
                    (Some(t), None) => t.to_string(),
                    _ => String::new(),
                };
                details = vec![
                    ("Album", tag(s, "Album").unwrap_or("").to_string()),
                    ("Track", number),
                    ("Year", tag(s, "Date").unwrap_or("").chars().take(4).collect()),
                    ("Genre", tag(s, "Genre").unwrap_or("").to_string()),
                    ("Length", s.duration.map_or(String::new(), |d| fmt_time(d.as_secs_f64()))),
                ];
            }
            details.push(("File", file.clone()));
            Item { cover, title, subtitle: song.and_then(|s| s.artist.clone()).unwrap_or_default(), details }
        }
    }
}

/// Draws the pane over the whole `ui`. Returns what a click on an option chose.
pub fn show(ui: &mut Ui, options: &mut Options, env: &Env, covers: &mut Covers) -> Option<Action> {
    let item = item(&options.target, env.albums, env.queue);
    let avail = ui.available_size();
    let mut chosen = None;
    if avail.x > avail.y {
        let side = avail.y.min(avail.x * 0.5);
        ui.horizontal_top(|ui| {
            draw_cover(ui, &item.cover, side, covers);
            ui.add_space(6.0);
            ui.allocate_ui(vec2(ui.available_width(), avail.y), |ui| {
                ui.vertical(|ui| chosen = details(ui, &item, options, env.playlists))
            });
        });
    } else {
        let side = avail.x.min(avail.y * 0.45);
        ui.vertical_centered(|ui| draw_cover(ui, &item.cover, side, covers));
        chosen = details(ui, &item, options, env.playlists);
    }
    chosen
}

/// The title, the details and the options, in a column.
fn details(ui: &mut Ui, item: &Item, options: &mut Options, playlists: &[String]) -> Option<Action> {
    // A little larger than the body text, like Now playing's.
    let size = egui::TextStyle::Body.resolve(ui.style()).size * 1.25;
    ui.add_space(size * 0.5);
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(RichText::new(&item.title).size(size * 1.2).strong()).truncate());
        ui.add(egui::Label::new(RichText::new(&item.subtitle).size(size * 0.85).weak()).truncate());
    });
    ui.add_space(size * 0.8);
    let mut list = DescriptionList::new().size(Size::Large).label_width(size * 6.0);
    for (label, value) in item.details.iter().filter(|(_, v)| !v.is_empty()) {
        list = list.item(*label, value.as_str(), 1);
    }
    ui.add(list);
    ui.add_space(size);
    // The options sit right below the details, in room for a few rows.
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size * 6.0), egui::Sense::hover());
    buttons(ui, rect, options, playlists)
}
