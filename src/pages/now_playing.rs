//! Now playing: the album cover and the queue. Wide window: cover left, tracks right.
//! Tall window: cover on top, tracks below. Search, sort and the options of a song open in place.

use super::options::Target;
use super::prompt::{Mode, Out, Prompt};
use super::widgets::{Entry, entry, row, rows, soft};
use super::{Env, LIST_TEXT, WIDE_LIST, cover_page, fmt_time, heading, text_size};
use crate::{
    backend::Backend,
    config::Keys,
    covers::Covers,
    library,
    player::{Cmd, Track},
};
use egui::{Event, Ui};
use std::hash::{DefaultHasher, Hash, Hasher};

/// The queue page's state: the prompts and the highlight (in `prompt`), and the last sort used, which the sort guide
/// underlines. Nothing used yet counts as "number", the order an album is queued in.
#[derive(Default)]
pub struct State {
    pub prompt: Prompt,
    random: bool,
    flipped: bool,
}

impl State {
    /// The highlight starts on the song that is playing.
    pub fn focus_playing(&mut self, position: usize) {
        if self.prompt.query.trim().is_empty() {
            self.prompt.selected = position;
            self.prompt.reveal = true;
        }
    }

    /// The queue was replaced by an album, which is in number order again.
    pub fn reset_sort(&mut self) {
        (self.random, self.flipped) = (false, false);
    }

    /// Feeds one input event: the keys that open the prompts, and the letters of the sort list.
    pub fn handle(&mut self, event: &Event, keys: &Keys, queue: &[Track], playing: Option<usize>, backend: &Backend) {
        if let Out::Sort(c) = self.prompt.handle(event, keys) {
            self.sort(c, queue, playing, backend);
        }
    }

    /// Reorders the queue for a sort letter, remembers it and closes the sort list.
    fn sort(&mut self, letter: char, queue: &[Track], playing: Option<usize>, backend: &Backend) {
        if !reorder(letter, queue, playing, backend) {
            return;
        }
        match letter {
            'f' => self.flipped = !self.flipped,
            _ => (self.random, self.flipped) = (letter == 'r', false),
        }
        self.prompt.done_sorting();
    }

    /// The sort guide's entries.
    fn sort_entries(&self) -> Vec<Entry> {
        let current = [!self.random, self.random, self.flipped];
        SORTS.iter().zip(current).map(|((key, name), current)| entry(key, name, current)).collect()
    }
}

/// The sort letters of the queue and what they are called: number (the right order), random and flip.
const SORTS: [(&str, &str); 3] = [("n", "number"), ("r", "random"), ("f", "flip")];

/// Puts the queue in the order a sort letter asks for. The song that is playing keeps playing.
/// Returns false for a letter that is not a sort.
fn reorder(letter: char, queue: &[Track], playing: Option<usize>, backend: &Backend) -> bool {
    let number =
        |s: &Track, tag: &str| s.tag(tag).and_then(|v| v.split('/').next()?.trim().parse::<u32>().ok()).unwrap_or(0);
    let mut songs: Vec<&Track> = queue.iter().collect();
    match letter {
        'n' => songs.sort_by_key(|s| (number(s, "Disc"), number(s, "Track"), s.file.clone())),
        'r' => {
            let seed =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
            songs.sort_by_cached_key(|s| {
                let mut h = DefaultHasher::new();
                (seed, s.id).hash(&mut h);
                h.finish()
            });
            // What plays now stays first; the others follow in the shuffled order.
            if let Some(i) =
                playing.and_then(|p| queue.get(p)).and_then(|now| songs.iter().position(|s| s.id == now.id))
            {
                let now = songs.remove(i);
                songs.insert(0, now);
            }
        }
        'f' => songs.reverse(),
        _ => return false,
    }
    backend.send(Cmd::Order(songs.iter().map(|s| s.id).collect()));
    true
}

/// What a search matches a song against: "title artist album", lowercase.
fn haystack(s: &Track) -> String {
    let (artist, album) = (s.artist.as_deref().unwrap_or(""), s.tag("Album").unwrap_or(""));
    format!("{} {artist} {album}", s.title.as_deref().unwrap_or(&s.file)).to_lowercase()
}

/// `focused`: the queue has the keyboard, so the highlighted row is marked.
pub fn show(
    ui: &mut Ui,
    st: &mut State,
    focused: bool,
    env: &Env,
    current: &Track,
    covers: &mut Covers,
    backend: &Backend,
) {
    let cover = library::cover_of(env.albums, current);

    cover_page(ui, &cover, covers, |ui, wide| tracks(ui, st, focused, env, current, backend, wide));
}

/// The heading, the search field or sort list when open, and the songs, under the cover.
fn tracks(ui: &mut Ui, st: &mut State, focused: bool, env: &Env, current: &Track, backend: &Backend, wide: bool) {
    let queue = env.queue;
    let size = text_size(ui, env.np_scale);
    let album = current.tag("Album").unwrap_or("");
    heading(ui, size, album, current.artist.as_deref().unwrap_or(""));
    ui.add_space(size * 1.15);

    let playing = env.playing;
    // The search field and the sort list are there only while open, above the songs.
    st.prompt.search_field(ui, "queue");
    let entries = st.sort_entries();
    if let Some(n) = st.prompt.sort_list(ui, &entries) {
        st.sort(SORTS[n].0.chars().next().unwrap(), queue, playing, backend);
    }
    // The rows shown: every song in the queue's order, or the matches of a search, best first.
    let visible: Vec<usize> = if st.prompt.query.trim().is_empty() {
        (0..queue.len()).collect()
    } else {
        library::fuzzy(queue.iter().map(haystack), &st.prompt.query)
    };

    // The arrows move the highlight, Enter plays the highlighted song (and closes the search).
    let keys = st.prompt.frame(visible.len(), 1);
    let selected = keys.selected;
    if keys.enter
        && let Some(&song) = visible.get(selected)
    {
        backend.send(Cmd::PlayPos(song as u32));
        if st.prompt.close_after_play() {
            return;
        }
    }
    st.prompt.answer_options(
        focused,
        || visible.get(selected).map(|&i| Target::Song(queue[i].file.clone())),
        || Some(Target::Song(current.file.clone())),
    );

    // The songs are a little smaller than the heading above them, and much bigger when the pane is wide.
    let song_size = size * LIST_TEXT * if wide { WIDE_LIST } else { 1.0 };
    let list = keys.scroll(rows(visible.len(), song_size));
    let cursor = (focused && st.prompt.mode != Mode::Sort).then_some(selected);
    list.show(ui, |ui, i| {
        let song = visible[i];
        let s = &queue[song];
        let len = s.duration.map_or(String::new(), |d| fmt_time(d.as_secs_f64()));
        let row = song_row(ui, song_size, song + 1, s.name(), &len, playing == Some(song), cursor == Some(i));
        st.prompt.point(env.pointed, &row, i);
        if row.clicked() {
            backend.send(Cmd::PlayPos(song as u32));
        }
    });
}

/// A clickable row of the queue: number, title, duration at the right. The playing song has its own background and a
/// brighter title; the highlighted row has the hover background (a lighter one on the playing song, to still show).
fn song_row(ui: &mut Ui, size: f32, n: usize, title: &str, len: &str, playing: bool, lit: bool) -> egui::Response {
    let v = ui.visuals();
    let (active, hovered) = (v.widgets.active.bg_fill, v.widgets.hovered.bg_fill);
    let fill = match (playing, lit) {
        (true, true) => Some(active.lerp_to_gamma(egui::Color32::WHITE, 0.08)),
        (true, false) => Some(active),
        (false, true) => Some(hovered),
        (false, false) => None,
    };
    let color = if playing { v.text_color() } else { soft(ui) };
    let (resp, trail) = row(ui, size, (&n.to_string(), size * 2.0), (title, color), size * 3.2, fill);
    let (font, weak) = (egui::FontId::monospace(size), ui.visuals().weak_text_color());
    ui.painter().text(trail.right_center(), egui::Align2::RIGHT_CENTER, len, font, weak);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
