//! Album grid: click an album to play it. Search and sort open in place above the grid.

use super::{paint_cover, paint_placeholder};
use crate::{backend::{Backend, Cmd}, config::Keys, covers::Covers, library::{self, Album, Sort}, view::Nav};
use egui::{Event, Id, Key, RichText, Sense, Ui, vec2};
use fastframe_ui::{Input, Kbd, VirtualList, input_styles};

/// Smallest cover edge; covers grow from here so the columns fill the whole width.
const MIN_COVER: f32 = 180.0;
/// Height under the cover: album name + artist line (~41) plus the empty space before the next row.
const TEXT_H: f32 = 48.0;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Idle,
    Search,
    Sort,
}

pub struct State {
    mode: Mode,
    /// What the grid is filtered by; kept after the search field closes.
    query: String,
    /// The search field has just opened and takes the keyboard next frame.
    focus: bool,
    /// The highlighted album (while searching, 0 is the best match), and the moves and Enter waiting for the grid.
    selected: usize,
    steps: (i32, i32),
    enter: bool,
    sort: Sort,
    reverse: bool,
    /// Picks the order of the random sort.
    seed: u64,
}

impl Default for State {
    fn default() -> Self {
        Self { mode: Mode::Idle, query: String::new(), focus: false, selected: 0, steps: (0, 0), enter: false, sort: Sort::Artist, reverse: false, seed: 0 }
    }
}

impl State {
    /// A list or the search field is open and takes the typed characters.
    pub fn prompting(&self) -> bool {
        self.mode != Mode::Idle
    }

    /// The search field is open: it takes the letters, Space included.
    pub fn searching(&self) -> bool {
        self.mode == Mode::Search
    }

    /// Moves the highlight (the grid applies it) or plays the highlighted album.
    pub fn nav(&mut self, nav: Nav) {
        match nav {
            Nav::Left => self.steps.0 -= 1,
            Nav::Right => self.steps.0 += 1,
            Nav::Up => self.steps.1 -= 1,
            Nav::Down => self.steps.1 += 1,
            Nav::Enter => self.enter = true,
        }
    }

    /// Feeds one input event: the keys that open the search field and the sort list, Escape in them, and the
    /// letters of the sort list.
    pub fn handle(&mut self, event: &Event, keys: &Keys) {
        let pressed = |k: Key| matches!(event, Event::Key { key, pressed: true, .. } if *key == k);
        match (self.mode, event) {
            (Mode::Idle, Event::Text(t)) if *t == keys.search => {
                self.mode = Mode::Search;
                self.focus = true;
            }
            (Mode::Idle, Event::Text(t)) if *t == keys.sort => {
                self.mode = Mode::Sort;
                self.focus = true;
            }
            (Mode::Search, _) if pressed(Key::Escape) => {
                self.query.clear();
                self.mode = Mode::Idle;
            }
            (Mode::Sort, Event::Text(t)) if t.eq_ignore_ascii_case(FLIP) => self.toggle_reverse(),
            (Mode::Sort, Event::Text(t)) => {
                let letter = t.chars().next().filter(|_| t.chars().count() == 1);
                if let Some(sort) = letter.and_then(|c| Sort::from_key(c.to_ascii_lowercase())) {
                    self.pick(sort);
                }
            }
            (Mode::Sort, _) if pressed(Key::Escape) => self.mode = Mode::Idle,
            _ => {}
        }
    }

    fn pick(&mut self, sort: Sort) {
        self.sort = sort;
        // A new shuffle each time the random order is picked.
        self.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        self.selected = 0;
        self.mode = Mode::Idle;
    }

    fn toggle_reverse(&mut self) {
        self.reverse = !self.reverse;
        self.selected = 0;
        self.mode = Mode::Idle;
    }
}

/// Size of a sort tile (a keycap and a name), in points.
const TILE_W: f32 = 120.0;
const TILE_H: f32 = 32.0;

/// The letter in the sort list that flips (reverses) the current order.
const FLIP: &str = "f";

/// `focused`: the albums have the keyboard, so the highlighted cover is marked.
pub fn show(ui: &mut Ui, st: &mut State, focused: bool, albums: &[Album], covers: &mut Covers, backend: &Backend) {
    // The search field is there only while searching; the grid is filtered by it, best match first.
    if st.mode == Mode::Search {
        let id = Id::unique("albums-search");
        let typed = Input::search(&mut st.query).id(id).style(&input_styles::Inline).placeholder("Search albums").width(ui.available_width()).show(ui);
        if typed.response.changed() {
            st.selected = 0;
        }
        if std::mem::take(&mut st.focus) {
            Input::focus(ui.ctx(), id);
        }
        ui.add_space(4.0);
    }
    if st.mode == Mode::Sort {
        sort_list(ui, st);
        ui.add_space(4.0);
    }
    let list: Vec<&Album> = if st.query.trim().is_empty() {
        let mut all: Vec<&Album> = albums.iter().collect();
        st.sort.apply(&mut all, st.reverse, st.seed);
        all
    } else {
        library::search(albums, &st.query)
    };

    // Covers grow from MIN_COVER so the columns fill the width; the grid then lays out only the rows in view.
    let gap = ui.spacing().item_spacing.x;
    let cols = ((ui.available_width() + gap) / (MIN_COVER + gap)).floor().max(1.0);
    let side = ((ui.available_width() - gap * (cols - 1.0)) / cols).floor().max(1.0);
    // The grid spaces rows by `gap` too; shorten the cell so rows keep the pitch the text height was tuned for.
    let cell_h = side + TEXT_H + ui.spacing().item_spacing.y - gap;

    // The arrows move the highlight, Enter plays the highlighted album (and closes the search).
    let steps = std::mem::take(&mut st.steps);
    let moved = steps != (0, 0) && !list.is_empty();
    if moved {
        let step = steps.0 as i64 + steps.1 as i64 * cols as i64;
        st.selected = (st.selected as i64 + step).clamp(0, list.len() as i64 - 1) as usize;
    }
    st.selected = st.selected.min(list.len().saturating_sub(1));
    if std::mem::take(&mut st.enter) {
        if let Some(album) = list.get(st.selected) {
            backend.send(Cmd::PlayAlbum(album.files.clone()));
            if st.mode == Mode::Search {
                st.query.clear();
                st.selected = 0;
                st.mode = Mode::Idle;
                return;
            }
        }
    }

    let mut grid = VirtualList::grid(list.len(), vec2(side, cell_h), gap).scrollable(|s| s.auto_shrink(false));
    if moved {
        grid = grid.scroll_to(st.selected, None);
    }
    let highlighted = (focused && st.mode != Mode::Sort).then_some(st.selected);
    grid.show(ui, |ui, i| {
        if cell(ui, list[i], side, highlighted == Some(i), covers) {
            backend.send(Cmd::PlayAlbum(list[i].files.clone()));
        }
    });
}

/// The sort list: a "Sort by:" line like the search field's, then each order and the flip switch in a grid, each
/// next to the key that picks it. Clicking one picks it too.
fn sort_list(ui: &mut Ui, st: &mut State) {
    let id = Id::unique("albums-sort");
    let mut prompt = String::from("Sort by:");
    Input::new(&mut prompt).id(id).readonly(true).style(&input_styles::Inline).width(ui.available_width()).show(ui);
    if std::mem::take(&mut st.focus) {
        Input::focus(ui.ctx(), id);
    }
    // Fixed-size tiles (keycap and name; the current order and an active flip are bold) spread evenly: as many
    // columns as fit, so a wide space gives one row and a narrow one a single column.
    let tiles: Vec<(String, &str, bool)> =
        Sort::ALL.iter().map(|s| (s.key().to_string(), s.label(), *s == st.sort)).chain([(FLIP.to_string(), "flip", st.reverse)]).collect();
    let width = ui.available_width();
    let cols = ((width / TILE_W).floor() as usize).clamp(1, tiles.len());
    let pitch = width / cols as f32;
    let (area, _) = ui.allocate_exact_size(vec2(width, tiles.len().div_ceil(cols) as f32 * TILE_H), Sense::hover());
    let mut chosen = None;
    for (n, (key, name, bold)) in tiles.into_iter().enumerate() {
        let origin = area.min + vec2((n % cols) as f32 * pitch, (n / cols) as f32 * TILE_H);
        let tile = egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(origin, vec2(pitch, TILE_H))).layout(egui::Layout::left_to_right(egui::Align::Center));
        ui.scope_builder(tile, |ui| {
            ui.add(Kbd::new(key.to_uppercase()));
            let mut name = name.to_string();
            name[..1].make_ascii_uppercase();
            let text = RichText::new(name);
            let label = ui.add(egui::Label::new(if bold { text.strong() } else { text }).sense(Sense::click()));
            if label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chosen = Some(n);
            }
        });
    }
    match chosen {
        Some(n) => match Sort::ALL.get(n) {
            Some(sort) => st.pick(*sort),
            None => st.toggle_reverse(),
        },
        None => {}
    }
}

/// A cover with the album name and the artist under it, filling the cell the grid gives it.
fn cell(ui: &mut Ui, a: &Album, side: f32, highlighted: bool, covers: &mut Covers) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    match covers.get(ui.ctx(), &a.cover, thumb_px(ui, side)) {
        Some(tex) => paint_cover(ui, rect, &tex),
        None => paint_placeholder(ui, rect),
    }
    if highlighted {
        ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(3.0, ui.visuals().strong_text_color()), egui::StrokeKind::Inside);
    } else if resp.hovered() {
        ui.painter().rect_stroke(rect, 0.0, ui.visuals().widgets.hovered.fg_stroke, egui::StrokeKind::Inside);
    }
    ui.add_space(6.0); // air between the cover and the album name
    ui.add(egui::Label::new(RichText::new(&a.name).strong()).truncate());
    let sub = if a.year.is_empty() { a.artist.clone() } else { format!("{} · {}", a.artist, a.year) };
    ui.add(egui::Label::new(RichText::new(sub).weak()).truncate());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// Thumbnail resolution for an on-screen edge, in 128 px steps so resizing reuses cached files.
fn thumb_px(ui: &Ui, side: f32) -> u32 {
    ((side * ui.pixels_per_point() / 128.0).ceil() as u32).clamp(2, 8) * 128
}
