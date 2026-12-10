//! Album grid: click an album to play it. Search, sort and the options of an album open in place.

use super::prompt::{Mode, Out, Prompt, Target, capitalized};
use super::{paint_cover, paint_placeholder};
use crate::{backend::{Backend, Cmd}, config::Keys, covers::Covers, library::{self, Album, Sort}, view::Nav};
use egui::{Align, Event, RichText, Sense, Ui, vec2};
use fastframe_ui::VirtualList;

/// Smallest cover edge; covers grow from here so the columns fill the whole width.
const MIN_COVER: f32 = 180.0;
/// Height under the cover: album name + artist line (~41) plus the empty space before the next row.
const TEXT_H: f32 = 48.0;

/// The letter in the sort list that flips (reverses) the current order.
const FLIP: &str = "f";

pub struct State {
    pub prompt: Prompt,
    sort: Sort,
    reverse: bool,
    /// Picks the order of the random sort.
    seed: u64,
    /// The options key was pressed: the next frame says which album they are for.
    want_options: bool,
    /// The album the options were asked for, to be taken by the app.
    target: Option<Target>,
}

impl Default for State {
    fn default() -> Self {
        Self { prompt: Prompt::default(), sort: Sort::Artist, reverse: false, seed: 0, want_options: false, target: None }
    }
}

impl State {
    pub fn nav(&mut self, nav: Nav) {
        self.prompt.nav(nav);
    }

    /// Asks for the options of the highlighted album (or, with nothing highlighted, the playing one).
    pub fn ask_options(&mut self) {
        self.want_options = true;
    }

    /// The album the options were asked for, once the grid has found it.
    pub fn take_target(&mut self) -> Option<Target> {
        self.target.take()
    }

    /// Feeds one input event: the keys that open the prompts, and the letters of the sort list.
    pub fn handle(&mut self, event: &Event, keys: &Keys) {
        match self.prompt.handle(event, keys) {
            Out::Sort(c) if c.to_string() == FLIP => self.toggle_reverse(),
            Out::Sort(c) => {
                if let Some(sort) = Sort::from_key(c) {
                    self.pick(sort);
                }
            }
            Out::None => {}
        }
    }

    fn pick(&mut self, sort: Sort) {
        self.sort = sort;
        // A new shuffle each time the random order is picked.
        self.seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        self.prompt.done_sorting();
    }

    fn toggle_reverse(&mut self) {
        self.reverse = !self.reverse;
        self.prompt.done_sorting();
    }
}

/// `focused`: the albums have the keyboard, so the highlighted cover is marked.
/// `playing`: the folder of the song that is playing, for the options when nothing is highlighted.
pub fn show(ui: &mut Ui, st: &mut State, focused: bool, playing: Option<&str>, albums: &[Album], covers: &mut Covers, backend: &Backend) {
    // The search field and the sort list are there only while open, above the grid.
    st.prompt.field(ui, "Search albums", "albums");
    let tiles: Vec<_> =
        Sort::ALL.iter().map(|s| (s.key().to_string(), capitalized(s.label()), *s == st.sort)).chain([(FLIP.to_string(), "Flip".to_string(), st.reverse)]).collect();
    if let Some(n) = st.prompt.sort_list(ui, "albums", &tiles) {
        match Sort::ALL.get(n) {
            Some(sort) => st.pick(*sort),
            None => st.toggle_reverse(),
        }
    }
    let list: Vec<&Album> = if st.prompt.query.trim().is_empty() {
        let mut all: Vec<&Album> = albums.iter().collect();
        st.sort.apply(&mut all, st.reverse, st.seed);
        all
    } else {
        library::search(albums, &st.prompt.query)
    };

    // Covers grow from MIN_COVER so the columns fill the width; the grid then lays out only the rows in view.
    let gap = ui.spacing().item_spacing.x;
    let cols = ((ui.available_width() + gap) / (MIN_COVER + gap)).floor().max(1.0);
    let side = ((ui.available_width() - gap * (cols - 1.0)) / cols).floor().max(1.0);
    // The grid spaces rows by `gap` too; shorten the cell so rows keep the pitch the text height was tuned for.
    let cell_h = side + TEXT_H + ui.spacing().item_spacing.y - gap;

    // The arrows move the highlight, Enter plays the highlighted album (and closes the search).
    let reveal = st.prompt.step(list.len(), cols as usize);
    let top = st.prompt.take_top();
    let selected = st.prompt.selected;
    if st.prompt.take_enter() {
        if let Some(album) = list.get(selected) {
            backend.send(Cmd::PlayAlbum(album.files.clone()));
            if st.prompt.mode == Mode::Search {
                st.prompt.close_search();
                return;
            }
        }
    }
    if std::mem::take(&mut st.want_options) {
        let album = if focused { list.get(selected).map(|a| a.dir.as_str()) } else { playing };
        st.target = album.map(|dir| Target::Album(dir.to_string()));
    }

    let mut grid = VirtualList::grid(list.len(), vec2(side, cell_h), gap).scrollable(|s| s.auto_shrink(false));
    if top {
        grid = grid.scroll_to(0, Some(Align::Min));
    } else if reveal {
        grid = grid.scroll_to(selected, None);
    }
    let highlighted = (focused && st.prompt.mode != Mode::Sort).then_some(selected);
    grid.show(ui, |ui, i| {
        if cell(ui, list[i], side, highlighted == Some(i), covers) {
            backend.send(Cmd::PlayAlbum(list[i].files.clone()));
        }
    });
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
