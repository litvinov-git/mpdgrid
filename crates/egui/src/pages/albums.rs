//! Album grid: click an album to play it. Search, sort and the options of an album open in place.

use super::Env;
use super::draw_cover;
use super::prompt::{INVERT, Out, Prompt};
use crate::{
    backend::Backend,
    config::Keys,
    covers::Covers,
    library::{self, Album, Sort},
    player::Cmd,
};
use deskkit::widgets::entry;
use egui::{Event, RichText, Sense, Ui, vec2};
use fastframe_ui::VirtualList;
use mpdgrid_core::options::Target;
use std::path::Path;

/// Smallest cover edge; covers grow from here so the columns fill the whole width.
const MIN_COVER: f32 = 180.0;
/// Height under the cover: album name + artist line (~41) plus the empty space before the next row.
const TEXT_H: f32 = 48.0;

/// Width left unused when sizing the covers (see `show`).
pub const SPARE: f32 = 2.0;

/// The album grid's state: the prompts and the highlight (in `prompt`), and the sort order.
pub struct State {
    pub prompt: Prompt,
    /// The order of the grid while nothing is searched for.
    sort: Sort,
    /// That order is inverted.
    reverse: bool,
    /// Picks the order of the random sort.
    seed: u64,
    /// An album was just played, replacing the queue: taken by the app.
    pub played: bool,
}

impl Default for State {
    /// Starts sorted by artist, nothing inverted.
    fn default() -> Self {
        // The albums start with their first cover highlighted.
        let mut prompt = Prompt::default();
        prompt.item = true;
        Self { prompt, sort: Sort::Artist, reverse: false, seed: 0, played: false }
    }
}

impl State {
    /// Feeds one input event: the keys that open the prompts, and the letters of the sort list.
    pub fn handle(&mut self, event: &Event, keys: &Keys) {
        if let Out::Sort(c) = self.prompt.handle(event, keys) {
            self.sort(c);
        }
    }

    /// A sort letter: inverts the order, or sorts anew, not inverted (a random order is shuffled again each time). Closes the
    /// sort list.
    fn sort(&mut self, letter: char) {
        if letter == INVERT {
            self.reverse = !self.reverse;
        } else if let Some(sort) = Sort::from_key(letter) {
            (self.sort, self.reverse, self.seed) = (sort, false, library::seed());
        } else {
            return;
        }
        self.prompt.done_sorting();
    }
}

/// `focused`: the albums have the keyboard, so the highlighted cover is marked.
pub fn show(ui: &mut Ui, st: &mut State, focused: bool, env: &Env, covers: &mut Covers, backend: &Backend) {
    let albums = env.albums;
    // The folder of the song that is playing: where the options go when no album is highlighted.
    let playing = env.current().and_then(|s| Path::new(&s.file).parent().map(|p| p.to_string_lossy().into_owned()));
    // The search field and the sort list are there only while open, above the grid.
    let sorts = Sort::ALL.iter().map(|s| entry(&s.key().to_string(), s.label(), *s == st.sort));
    let entries: Vec<_> = sorts.chain([entry(&INVERT.to_string(), "invert", st.reverse)]).collect();
    if let Some(letter) = st.prompt.controls(ui, "albums", &entries, focused) {
        st.sort(letter);
    }
    let list: Vec<&Album> = match st.prompt.matches(albums.iter().map(|a| a.search.as_str())) {
        Some(found) => found.into_iter().map(|i| &albums[i]).collect(),
        None => {
            let mut all: Vec<&Album> = albums.iter().collect();
            st.sort.apply(&mut all, st.reverse, st.seed);
            all
        }
    };

    // Covers grow from MIN_COVER so the columns fill the width; the grid then lays out only the rows in view.
    let gap = ui.spacing().item_spacing.x;
    let cols = ((ui.available_width() + gap) / (MIN_COVER + gap)).floor().max(1.0);
    // The list measures its width again inside its scroll area, where it can come out a hair narrower: with an exact fit
    // it would then drop a whole column, so leave a little spare.
    let side = ((ui.available_width() - SPARE - gap * (cols - 1.0)) / cols).floor().max(1.0);
    // The grid spaces rows by `gap` too; shorten the cell so rows keep the pitch the text height was tuned for.
    let cell_h = side + TEXT_H + ui.spacing().item_spacing.y - gap;

    // The arrows move the highlight, Enter plays the highlighted album (and closes the search).
    let keys = st.prompt.frame(list.len(), cols as usize);
    let selected = keys.selected;
    if keys.enter
        && let Some(album) = list.get(selected)
    {
        backend.send(Cmd::PlayAlbum(album.files.clone()));
        st.played = true;
        if st.prompt.close_after_play() {
            return;
        }
    }
    st.prompt.answer_options(
        focused,
        || list.get(selected).map(|a| Target::Album(a.dir.clone())),
        || playing.map(Target::Album),
    );

    let grid = keys.scroll(VirtualList::grid(list.len(), vec2(side, cell_h), gap).scrollable(|s| s.auto_shrink(false)));
    let highlighted = st.prompt.highlighted(focused);
    grid.show(ui, |ui, i| {
        let cover = cell(ui, list[i], side, highlighted == Some(i), covers);
        st.prompt.point(env.pointed, &cover, i);
        if cover.clicked() {
            backend.send(Cmd::PlayAlbum(list[i].files.clone()));
            st.played = true;
            st.prompt.close_after_play();
        }
    });
}

/// A cover with the album name and the artist under it, filling the cell the grid gives it.
fn cell(ui: &mut Ui, a: &Album, side: f32, highlighted: bool, covers: &mut Covers) -> egui::Response {
    let resp = draw_cover(ui, &a.cover, side, thumb_px(ui, side), Sense::click(), covers);
    if highlighted {
        ui.painter().rect_stroke(resp.rect, 0.0, ui.visuals().widgets.hovered.fg_stroke, egui::StrokeKind::Inside);
    }
    ui.add_space(6.0); // air between the cover and the album name
    ui.add(egui::Label::new(RichText::new(&a.name).strong()).truncate());
    let sub = if a.year.is_empty() { a.artist.clone() } else { format!("{} · {}", a.artist, a.year) };
    ui.add(egui::Label::new(RichText::new(sub).weak()).truncate());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Thumbnail resolution for an on-screen edge, in 128 px steps so resizing reuses cached files.
fn thumb_px(ui: &Ui, side: f32) -> u32 {
    ((side * ui.pixels_per_point() / 128.0).ceil() as u32).clamp(2, 8) * 128
}
