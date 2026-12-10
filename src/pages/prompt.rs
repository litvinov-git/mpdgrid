//! What the album grid and the queue have in common: the search field, the sort list and the options of an item
//! (add to a playlist, queue, new playlist), all drawn in place and driven by single keys.

use crate::{backend::{Backend, Cmd}, config::Keys, view::Nav};
use egui::{Align, Event, Id, Key, Layout, Rect, RichText, Sense, Ui, UiBuilder, vec2};
use fastframe_ui::{Input, Kbd, input_styles};

/// Size of a tile (a keycap and a name), in points.
const TILE_W: f32 = 120.0;
const TILE_H: f32 = 32.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Idle,
    Search,
    Sort,
}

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
    /// Carries the action out for these files.
    pub fn send(self, files: Vec<String>, backend: &Backend) {
        match self {
            Action::Queue => backend.send(Cmd::Queue(files)),
            Action::AddTo(name) | Action::New(name) => backend.send(Cmd::Playlist(name, files)),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// Add to, queue or new.
    Menu,
    /// Which playlist to add to.
    Playlists,
    /// The name of the new playlist.
    Name,
}

/// The options of an item, open in the item's place.
pub struct Options {
    stage: Stage,
    name: String,
    /// The name field has just opened and takes the keyboard.
    focus: bool,
}

enum Step {
    Stay,
    Close,
    Do(Action),
}

impl Options {
    fn new() -> Self {
        Self { stage: Stage::Menu, name: String::new(), focus: false }
    }

    fn handle(&mut self, event: &Event, close: &str, playlists: &[String]) -> Step {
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
            Stage::Name if pressed(Key::Enter) && !self.name.trim().is_empty() => Step::Do(Action::New(self.name.trim().to_string())),
            Stage::Name => Step::Stay,
        }
    }
}

/// What an event did that its page has to carry out.
pub enum Out {
    None,
    /// A letter in the sort list.
    Sort(char),
    /// An option was chosen.
    Do(Action),
}

/// The state both pages share: which prompt is open, the search text, the highlighted item and the moves waiting.
pub struct Prompt {
    pub mode: Mode,
    pub query: String,
    /// The search field has just opened and takes the keyboard next frame.
    focus: bool,
    /// The highlighted item (while searching, 0 is the best match).
    pub selected: usize,
    steps: (i32, i32),
    enter: bool,
    /// The list changed under the highlight (a new search): scroll back to the top.
    pub top: bool,
    /// Scroll the highlight into view this frame.
    pub reveal: bool,
    pub options: Option<Options>,
}

impl Default for Prompt {
    fn default() -> Self {
        Self { mode: Mode::Idle, query: String::new(), focus: false, selected: 0, steps: (0, 0), enter: false, top: false, reveal: false, options: None }
    }
}

impl Prompt {
    /// Something is open that takes the typed characters.
    pub fn prompting(&self) -> bool {
        self.mode != Mode::Idle || self.options.is_some()
    }

    /// Options are open: they take every key.
    pub fn modal(&self) -> bool {
        self.options.is_some()
    }

    /// A text field has the keyboard: the search field, or the name of a new playlist.
    pub fn takes_text(&self) -> bool {
        match &self.options {
            Some(o) => o.stage == Stage::Name,
            None => self.mode == Mode::Search,
        }
    }

    /// Options are open and no field is: no key should reach a widget behind them.
    pub fn swallows_keys(&self) -> bool {
        self.options.as_ref().is_some_and(|o| o.stage != Stage::Name)
    }

    pub fn nav(&mut self, nav: Nav) {
        match nav {
            Nav::Left => self.steps.0 -= 1,
            Nav::Right => self.steps.0 += 1,
            Nav::Up => self.steps.1 -= 1,
            Nav::Down => self.steps.1 += 1,
            Nav::Enter => self.enter = true,
        }
    }

    /// The keys that open and close the prompts. Sort letters and chosen options go back to the page.
    pub fn handle(&mut self, event: &Event, keys: &Keys, playlists: &[String]) -> Out {
        if let Some(options) = &mut self.options {
            return match options.handle(event, &keys.options, playlists) {
                Step::Stay => Out::None,
                Step::Close => {
                    self.options = None;
                    Out::None
                }
                Step::Do(action) => {
                    self.options = None;
                    Out::Do(action)
                }
            };
        }
        let pressed = |k: Key| matches!(event, Event::Key { key, pressed: true, .. } if *key == k);
        match (self.mode, event) {
            (Mode::Idle | Mode::Search, Event::Text(t)) if *t == keys.options => {
                self.options = Some(Options::new());
                self.reveal = true;
            }
            (Mode::Idle, Event::Text(t)) if *t == keys.search => {
                self.mode = Mode::Search;
                self.focus = true;
            }
            (Mode::Idle, Event::Text(t)) if *t == keys.sort => {
                self.mode = Mode::Sort;
                self.focus = true;
            }
            (Mode::Search, _) if pressed(Key::Escape) => self.close_search(),
            (Mode::Sort, Event::Text(t)) if t.chars().count() == 1 => return Out::Sort(t.chars().next().unwrap().to_ascii_lowercase()),
            (Mode::Sort, _) if pressed(Key::Escape) => self.mode = Mode::Idle,
            _ => {}
        }
        Out::None
    }

    /// Closes the search and shows everything again from the top.
    pub fn close_search(&mut self) {
        self.query.clear();
        self.mode = Mode::Idle;
        self.selected = 0;
        self.top = true;
    }

    /// A sort letter was used: the list closes and the highlight starts from the top.
    pub fn done_sorting(&mut self) {
        self.mode = Mode::Idle;
        self.selected = 0;
        self.top = true;
    }

    /// The search field, above the list, while searching.
    pub fn field(&mut self, ui: &mut Ui, placeholder: &str, salt: &str) {
        if self.mode != Mode::Search {
            return;
        }
        let id = Id::unique(("search", salt));
        let typed = Input::search(&mut self.query).id(id).style(&input_styles::Inline).placeholder(placeholder).width(ui.available_width()).show(ui);
        if typed.response.changed() {
            self.selected = 0;
            self.top = true;
        }
        if std::mem::take(&mut self.focus) {
            Input::focus(ui.ctx(), id);
        }
        ui.add_space(4.0);
    }

    /// The "Sort by:" line and the tiles, while sorting. Returns the tile that was clicked.
    pub fn sort_list(&mut self, ui: &mut Ui, salt: &str, tiles: &[(String, String, bool)]) -> Option<usize> {
        if self.mode != Mode::Sort {
            return None;
        }
        let id = Id::unique(("sort", salt));
        let mut line = String::from("Sort by:");
        Input::new(&mut line).id(id).readonly(true).style(&input_styles::Inline).width(ui.available_width()).show(ui);
        if std::mem::take(&mut self.focus) {
            Input::focus(ui.ctx(), id);
        }
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, tile_height(width, tiles.len())), Sense::hover());
        let chosen = tiles_in(ui, rect, tiles, true);
        ui.add_space(4.0);
        chosen
    }

    /// Applies the moves that came in since the last frame to a list of `len` items in rows of `cols`.
    /// Returns whether the highlight must be scrolled into view.
    pub fn step(&mut self, len: usize, cols: usize) -> bool {
        let steps = std::mem::take(&mut self.steps);
        let moved = steps != (0, 0) && len > 0;
        if moved {
            let step = steps.0 as i64 + steps.1 as i64 * cols as i64;
            self.selected = (self.selected as i64 + step).clamp(0, len as i64 - 1) as usize;
        }
        self.selected = self.selected.min(len.saturating_sub(1));
        moved || std::mem::take(&mut self.reveal) || self.options.is_some() || self.top
    }

    /// Enter was pressed since the last frame.
    pub fn take_enter(&mut self) -> bool {
        std::mem::take(&mut self.enter)
    }

    /// Whether the list has to jump back to the top this frame (and forgets it).
    pub fn take_top(&mut self) -> bool {
        std::mem::take(&mut self.top)
    }
}

/// A label with a capital first letter, for the names of the sort tiles.
pub fn capitalized(label: &str) -> String {
    let mut label = label.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    label
}

/// The height of `n` tiles laid out across `width`.
fn tile_height(width: f32, n: usize) -> f32 {
    let cols = ((width / TILE_W).floor() as usize).clamp(1, n.max(1));
    n.div_ceil(cols) as f32 * TILE_H
}

/// Fixed-size tiles (a keycap and a name; bold when set) over `rect`, as many columns as fit, so a wide space gives one
/// row and a narrow one a single column. `spread` divides the free width evenly between the columns; without it the
/// tiles are packed together and centred. Either way they are centred vertically. Returns the tile that was clicked.
fn tiles_in(ui: &mut Ui, rect: Rect, tiles: &[(String, String, bool)], spread: bool) -> Option<usize> {
    let cols = ((rect.width() / TILE_W).floor() as usize).clamp(1, tiles.len().max(1));
    let pitch = if spread { rect.width() / cols as f32 } else { TILE_W.min(rect.width()) };
    let left = if spread { rect.min.x } else { rect.center().x - pitch * cols as f32 / 2.0 };
    let top = rect.center().y - tiles.len().div_ceil(cols) as f32 * TILE_H / 2.0;
    let mut chosen = None;
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect));
    for (n, (key, name, bold)) in tiles.iter().enumerate() {
        let origin = egui::pos2(left + (n % cols) as f32 * pitch, top + (n / cols) as f32 * TILE_H);
        let tile = UiBuilder::new().max_rect(Rect::from_min_size(origin, vec2(pitch, TILE_H))).layout(Layout::left_to_right(Align::Center));
        inner.scope_builder(tile, |ui| {
            ui.add(Kbd::new(key.to_uppercase()));
            let text = RichText::new(name.as_str());
            let label = ui.add(egui::Label::new(if *bold { text.strong() } else { text }).truncate().sense(Sense::click()));
            if label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chosen = Some(n);
            }
        });
    }
    chosen
}

/// The options of an item, drawn over `rect` (the item's place), centred and a little inside it, so the frame that marks
/// the item never touches them. Returns what a click chose.
pub fn show_options(ui: &mut Ui, rect: Rect, options: &mut Options, playlists: &[String]) -> Option<Action> {
    ui.painter().rect_filled(rect, 0.0, ui.visuals().faint_bg_color.gamma_multiply(2.0));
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
            let shown: Vec<_> = playlists.iter().take(9.min(rows * cols)).enumerate().map(|(i, p)| ((i + 1).to_string(), p.clone(), false)).collect();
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
            Input::new(&mut options.name).id(id).style(&input_styles::Inline).placeholder("Playlist name").width(field.width()).show(&mut child);
            if std::mem::take(&mut options.focus) {
                Input::focus(ui.ctx(), id);
            }
        }
    }
    None
}
