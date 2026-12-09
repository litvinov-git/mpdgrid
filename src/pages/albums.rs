//! Album grid: click an album to play it. Search and sort open as FastFrame command palettes.

use super::{paint_cover, paint_placeholder};
use crate::{backend::{Backend, Cmd}, config::Keys, covers::Covers, library::{self, Album, Sort}};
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
    sort: Sort,
    reverse: bool,
    /// Picks the order of the random sort.
    seed: u64,
}

impl Default for State {
    fn default() -> Self {
        Self { mode: Mode::Idle, query: String::new(), focus: false, sort: Sort::Artist, reverse: false, seed: 0 }
    }
}

impl State {
    /// A palette is open and takes the typed characters.
    pub fn prompting(&self) -> bool {
        self.mode != Mode::Idle
    }

    /// Feeds one input event: the keys that open the search field and the sort palette, Escape and Enter
    /// in the search field, and the letters of the sort palette.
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
            (Mode::Idle, _) if pressed(Key::Escape) => self.query.clear(),
            (Mode::Search, _) if pressed(Key::Enter) => self.mode = Mode::Idle,
            (Mode::Search, _) if pressed(Key::Escape) => {
                self.query.clear();
                self.mode = Mode::Idle;
            }
            (Mode::Sort, Event::Text(t)) if t.eq_ignore_ascii_case(REVERSE) => self.toggle_reverse(),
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
        self.mode = Mode::Idle;
    }

    fn toggle_reverse(&mut self) {
        self.reverse = !self.reverse;
        self.mode = Mode::Idle;
    }
}

/// The letter in the sort list that reverses the current order.
const REVERSE: &str = "r";

pub fn show(ui: &mut Ui, st: &mut State, albums: &[Album], covers: &mut Covers, backend: &Backend) {
    // The search field is there only while searching; the grid is filtered by it, best match first.
    if st.mode == Mode::Search {
        let id = Id::unique("albums-search");
        Input::search(&mut st.query).id(id).style(&input_styles::Inline).placeholder("Search albums").width(ui.available_width()).show(ui);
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
    VirtualList::grid(list.len(), vec2(side, cell_h), gap)
        .scrollable(|s| s.auto_shrink(false))
        .show(ui, |ui, i| {
            if cell(ui, list[i], side, covers) {
                backend.send(Cmd::PlayAlbum(list[i].files.clone()));
            }
        });
}

/// The sort list: a "Sort by:" line like the search field's, then each order and the reverse switch next to
/// the letter that picks it. Clicking a row picks it too.
fn sort_list(ui: &mut Ui, st: &mut State) {
    let id = Id::unique("albums-sort");
    let mut prompt = String::from("Sort by:");
    Input::new(&mut prompt).id(id).readonly(true).style(&input_styles::Inline).width(ui.available_width()).show(ui);
    if std::mem::take(&mut st.focus) {
        Input::focus(ui.ctx(), id);
    }
    let mut chosen = None;
    egui::Grid::new("sort-list").num_columns(2).show(ui, |ui| {
        let row = |ui: &mut Ui, key: &str, text: String, bold: bool| {
            ui.add(Kbd::new(key));
            let text = RichText::new(text);
            let label = ui.add(egui::Label::new(if bold { text.strong() } else { text }).sense(Sense::click()));
            ui.end_row();
            label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
        };
        for sort in Sort::ALL {
            let mut name = sort.label().to_string();
            name[..1].make_ascii_uppercase();
            if row(ui, &sort.key().to_string(), name, sort == st.sort) {
                chosen = Some(Some(sort));
            }
        }
        if row(ui, REVERSE, format!("Reverse ({})", if st.reverse { "on" } else { "off" }), st.reverse) {
            chosen = Some(None);
        }
    });
    match chosen {
        Some(Some(sort)) => st.pick(sort),
        Some(None) => st.toggle_reverse(),
        None => {}
    }
}

/// A cover with the album name and the artist under it, filling the cell the grid gives it.
fn cell(ui: &mut Ui, a: &Album, side: f32, covers: &mut Covers) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    match covers.get(ui.ctx(), &a.cover, thumb_px(ui, side)) {
        Some(tex) => paint_cover(ui, rect, &tex),
        None => paint_placeholder(ui, rect),
    }
    if resp.hovered() {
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
