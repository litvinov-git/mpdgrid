//! The options of an item (add to a playlist, queue, new playlist) and the pane that shows them: the pane takes the
//! place of Now playing and shows the cover and the details of the album or song, with the options below.

use super::tiles::{TILE_H, TILE_W, capitalized, tile_height, tiles_in};
use super::{Env, LIST_TEXT, cover_page, fmt_time, heading, paint_text, text_size};
use crate::{
    backend::{Backend, Cmd},
    covers::{Cover, Covers},
    library::Album,
};
use egui::{Event, Id, Key, Rect, Sense, Ui, UiBuilder, vec2};
use fastframe_ui::{Input, VirtualList, input_styles};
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

    /// How tall the options are at this step, in a column `width` wide: just room for their tiles (or the name field).
    pub fn height(&self, width: f32, playlists: &[String]) -> f32 {
        let inner = width - 2.0 * PAD;
        let content = match self.stage {
            Stage::Menu => tile_height(inner, 3),
            Stage::Playlists => tile_height(inner, playlists.len().clamp(1, 9)),
            Stage::Name => TILE_H,
        };
        content + 2.0 * PAD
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
    let inner = rect.shrink(PAD);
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

/// The space around the options' tiles, in points.
const PAD: f32 = 4.0;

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
fn item(target: &Target, albums: &[Album], queue: &[Song]) -> Item {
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
            let dir = Path::new(file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            let cover = albums.iter().find(|a| a.dir == dir).map(|a| a.cover.clone()).unwrap_or(Cover {
                file: None,
                track: file.clone(),
                stamp: song.and_then(|(_, s)| s.last_mod.clone()).unwrap_or_default(),
            });
            let title = song
                .and_then(|(_, s)| s.title.clone())
                .unwrap_or_else(|| file.rsplit('/').next().unwrap_or(file).to_string());
            let mut details = vec![];
            if let Some((position, s)) = song {
                // Every tag the file has (the title and the artist are the heading), then what MPD knows about it.
                details.extend(rows(s.tags.iter(), &["Title", "Duration", "Time"]));
                details.push(("Length".to_string(), s.duration.map_or(String::new(), |d| length(d.as_secs_f64()))));
                details.push(("Modified".to_string(), s.last_mod.as_deref().unwrap_or("").chars().take(10).collect()));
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
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width(), options.height(ui.available_width(), env.playlists)),
        Sense::hover(),
    );
    let chosen = buttons(ui, rect, options, env.playlists);
    ui.add_space(size * 0.3);
    info_list(ui, &item.details, size * LIST_TEXT);
    chosen
}

/// The details as rows like the songs of the queue: the name in the first column, the value after it.
fn info_list(ui: &mut Ui, rows: &[(String, String)], size: f32) {
    let rows: Vec<_> = rows.iter().filter(|(_, v)| !v.is_empty()).collect();
    VirtualList::new(rows.len()).row_height(size * 2.0).scrollable(|s| s.auto_shrink(false)).show(ui, |ui, i| {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size * 2.0), Sense::hover());
        let inner = rect.shrink2(vec2(size * 0.6, 0.0));
        let name_w = size * 8.0;
        let (name, value) = rows[i];
        let (weak, text) = (ui.visuals().weak_text_color(), ui.visuals().text_color().gamma_multiply(0.8));
        paint_text(ui, inner.with_max_x(inner.left() + name_w), name, size, weak);
        paint_text(
            ui,
            Rect::from_min_max(inner.left_top() + vec2(name_w, 0.0), inner.right_bottom()),
            value,
            size,
            text,
        );
    });
}
