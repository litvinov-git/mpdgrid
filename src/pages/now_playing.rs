//! Now playing: the album cover and the queue. Wide window: cover left, tracks right.
//! Tall window: cover on top, tracks below. Search, sort and the options of a song open in place.

use super::prompt::{Action, Mode, Out, Prompt, capitalized, show_options};
use super::{fmt_time, paint_cover, paint_placeholder, paint_text};
use crate::{backend::{Backend, Cmd}, config::Keys, covers::{Cover, Covers}, library::{self, Album}, view::Nav};
use egui::{Align, Event, RichText, Sense, Ui, vec2};
use fastframe_ui::VirtualList;
use mpd::Song;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

const SCALING: f32 = 0.5;

pub struct State {
    pub prompt: Prompt,
    /// An option chosen with the keyboard, for the highlighted song.
    pending: Option<Action>,
}

impl Default for State {
    fn default() -> Self {
        Self { prompt: Prompt::default(), pending: None }
    }
}

impl State {
    pub fn nav(&mut self, nav: Nav) {
        self.prompt.nav(nav);
    }

    /// The highlight starts on the song that is playing.
    pub fn focus_playing(&mut self, position: usize) {
        if self.prompt.query.trim().is_empty() {
            self.prompt.selected = position;
            self.prompt.reveal = true;
        }
    }

    /// Feeds one input event: the keys that open the prompts, and the letters of the sort list and the options.
    pub fn handle(&mut self, event: &Event, keys: &Keys, playlists: &[String], queue: &[Song], playing: Option<usize>, backend: &Backend) {
        match self.prompt.handle(event, keys, playlists) {
            Out::Sort(c) => {
                if reorder(c, queue, playing, backend) {
                    self.prompt.done_sorting();
                }
            }
            Out::Do(action) => self.pending = Some(action),
            Out::None => {}
        }
    }
}

/// The sort letters of the queue and what they are called: number (the right order), random and flip.
const SORTS: [(&str, &str); 3] = [("n", "number"), ("r", "random"), ("f", "flip")];

/// Puts the queue in the order a sort letter asks for. The song that is playing keeps playing.
/// Returns false for a letter that is not a sort.
fn reorder(letter: char, queue: &[Song], playing: Option<usize>, backend: &Backend) -> bool {
    let number = |s: &Song, tag: &str| {
        s.tags.iter().find(|(k, _)| k.eq_ignore_ascii_case(tag)).and_then(|(_, v)| v.split('/').next()?.trim().parse::<u32>().ok()).unwrap_or(0)
    };
    let mut songs: Vec<&Song> = queue.iter().collect();
    match letter {
        'n' => songs.sort_by_key(|s| (number(s, "Disc"), number(s, "Track"), s.file.clone())),
        'r' => {
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
            songs.sort_by_cached_key(|s| {
                let mut h = DefaultHasher::new();
                (seed, s.place.map(|p| p.id.0)).hash(&mut h);
                h.finish()
            });
            // What plays now stays first; the others follow in the shuffled order.
            if let Some(i) = playing.and_then(|p| queue.get(p)).and_then(|now| songs.iter().position(|s| s.place == now.place)) {
                let now = songs.remove(i);
                songs.insert(0, now);
            }
        }
        'f' => songs.reverse(),
        _ => return false,
    }
    backend.send(Cmd::Order(songs.iter().filter_map(|s| s.place.map(|p| p.id.0)).collect()));
    true
}

/// What a search matches a song against: "title artist album", lowercase.
fn haystack(s: &Song) -> String {
    let tag = |key: &str| s.tags.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v.as_str());
    format!("{} {} {}", s.title.as_deref().unwrap_or(&s.file), s.artist.as_deref().unwrap_or(""), tag("Album")).to_lowercase()
}

/// `focused`: the queue has the keyboard, so the highlighted row is marked.
pub fn show(ui: &mut Ui, st: &mut State, focused: bool, playlists: &[String], albums: &[Album], queue: &[Song], current: &Song, scale: f32, covers: &mut Covers, backend: &Backend) {
    let dir = Path::new(&current.file).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let cover = albums.iter().find(|a| a.dir == dir).map(|a| a.cover.clone()).unwrap_or(Cover {
        file: None,
        track: current.file.clone(),
        stamp: current.last_mod.clone().unwrap_or_default(),
    });

    let avail = ui.available_size();
    if avail.x > avail.y {
        let side = avail.y.min(avail.x * 0.5);
        ui.horizontal_top(|ui| {
            draw_cover(ui, &cover, side, covers);
            ui.add_space(6.0);
            ui.allocate_ui(vec2(ui.available_width(), avail.y), |ui| ui.vertical(|ui| tracks(ui, st, focused, playlists, queue, current, scale, backend)));
        });
    } else {
        let side = avail.x.min(avail.y * 0.55);
        ui.vertical_centered(|ui| draw_cover(ui, &cover, side, covers));
        tracks(ui, st, focused, playlists, queue, current, scale, backend);
    }
}

fn draw_cover(ui: &mut Ui, cover: &Cover, side: f32, covers: &mut Covers) {
    let (rect, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
    match covers.get(ui.ctx(), cover, 1024) {
        Some(tex) => paint_cover(ui, rect, &tex),
        None => paint_placeholder(ui, rect),
    }
}

/// Sized from the body text size (the album page's scale), growing with the column width.
/// SCALING is how much of the window-width growth is kept: 0 = fixed size, 1 = full growth.
fn tracks(ui: &mut Ui, st: &mut State, focused: bool, playlists: &[String], queue: &[Song], current: &Song, scale: f32, backend: &Backend) {
    let base = egui::TextStyle::Body.resolve(ui.style()).size;
    let size = base + ((ui.available_width() / 30.0).clamp(base, 2.0 * base) - base) * SCALING;
    let size = size * scale; // config: now_playing_scale
    ui.add_space(size * 0.5); // the heading sits close to the cover
    let album = current.tags.iter().find(|(k, _)| k == "Album").map(|(_, v)| v.as_str()).unwrap_or("");
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(RichText::new(album).size(size * 1.2).strong()).truncate());
        ui.add(egui::Label::new(RichText::new(current.artist.clone().unwrap_or_default()).size(size * 0.85).weak()).truncate());
    });
    ui.add_space(size * 1.15);

    let playing = current.place.map(|p| p.pos as usize);
    // The search field and the sort list are there only while open, above the songs.
    st.prompt.field(ui, "Search songs", "queue");
    let tiles: Vec<_> = SORTS.iter().map(|(key, name)| (key.to_string(), capitalized(name), false)).collect();
    if let Some(n) = st.prompt.sort_list(ui, "queue", &tiles) {
        if reorder(SORTS[n].0.chars().next().unwrap(), queue, playing, backend) {
            st.prompt.done_sorting();
        }
    }
    // The rows shown: every song in the queue's order, or the matches of a search, best first.
    let visible: Vec<usize> =
        if st.prompt.query.trim().is_empty() { (0..queue.len()).collect() } else { library::fuzzy(queue.iter().map(haystack), &st.prompt.query) };

    // The arrows move the highlight, Enter plays the highlighted song (and closes the search).
    let reveal = st.prompt.step(visible.len(), 1);
    let top = st.prompt.take_top();
    let selected = st.prompt.selected;
    if st.prompt.take_enter() {
        if let Some(&song) = visible.get(selected) {
            backend.send(Cmd::PlayPos(song as u32));
            if st.prompt.mode == Mode::Search {
                st.prompt.close_search();
                return;
            }
        }
    }
    if let (Some(action), Some(&song)) = (st.pending.take(), visible.get(selected)) {
        action.send(vec![queue[song].file.clone()], backend);
    }

    let mut list = VirtualList::new(visible.len()).row_height(size * 2.0).scrollable(|s| s.auto_shrink(false));
    if top {
        list = list.scroll_to(0, Some(Align::Min));
    } else if reveal {
        list = list.scroll_to(selected, None);
    }
    let cursor = (focused && st.prompt.mode != Mode::Sort).then_some(selected);
    let mut options = st.prompt.options.take();
    let mut chosen = None;
    list.show(ui, |ui, i| {
        let song = visible[i];
        let s = &queue[song];
        match options.as_mut().filter(|_| i == selected) {
            // The options take the row's place.
            Some(options) => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), size * 2.0), Sense::hover());
                if let Some(action) = show_options(ui, rect, options, playlists) {
                    chosen = Some(action);
                }
            }
            None => {
                let title = s.title.clone().unwrap_or_else(|| s.file.rsplit('/').next().unwrap_or(&s.file).to_string());
                let len = s.duration.map_or(String::new(), |d| fmt_time(d.as_secs_f64()));
                if row(ui, size, song + 1, &title, &len, playing == Some(song), cursor == Some(i)) {
                    backend.send(Cmd::PlayPos(song as u32));
                }
            }
        }
    });
    st.prompt.options = if chosen.is_some() { None } else { options };
    if let (Some(action), Some(&song)) = (chosen, visible.get(selected)) {
        action.send(vec![queue[song].file.clone()], backend);
    }
}

/// A full-width clickable row: number, title (cut to fit), duration at the right.
fn row(ui: &mut Ui, size: f32, n: usize, title: &str, len: &str, playing: bool, cursor: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size * 2.0), Sense::click());
    let v = ui.visuals();
    let fill = if playing { Some(v.widgets.active.bg_fill) } else if resp.hovered() { Some(v.widgets.hovered.bg_fill) } else { None };
    // Softer than full-brightness text; the playing row is marked by its background and a brighter title.
    let (text, weak) = (if playing { v.text_color() } else { v.text_color().gamma_multiply(0.8) }, v.weak_text_color());
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    if cursor {
        ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(2.0, v.strong_text_color()), egui::StrokeKind::Inside);
    }
    let pad = size * 0.6;
    let (num_w, len_w) = (size * 2.0, size * 3.2);
    let inner = rect.shrink2(vec2(pad, 0.0));
    paint_text(ui, inner.with_max_x(inner.left() + num_w), &n.to_string(), size, weak);
    let title_rect = egui::Rect::from_min_max(inner.left_top() + vec2(num_w, 0.0), inner.right_bottom() - vec2(len_w, 0.0));
    paint_text(ui, title_rect, title, size, text);
    ui.painter().text(inner.right_center(), egui::Align2::RIGHT_CENTER, len, egui::FontId::monospace(size), weak);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
