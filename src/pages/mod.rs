pub mod albums;
pub mod now_playing;
pub mod options;
pub mod prompt;
pub mod tiles;

use crate::{
    covers::{Cover, Covers},
    library::Album,
};
use egui::{Align2, Color32, FontId, Rect, RichText, Ui, text::LayoutJob, vec2};
use mpd::Song;

/// How much bigger the song rows are when Now playing is wide (cover left, songs right): the column is tall and has room.
pub const WIDE_LIST: f32 = 1.25;

/// The text of the song rows (and of the details list) relative to the heading above them.
pub const LIST_TEXT: f32 = 0.92;

/// What the pages work from: the library, the queue, the stored playlists and what is playing.
pub struct Env<'a> {
    pub albums: &'a [Album],
    pub queue: &'a [Song],
    pub playlists: &'a [String],
    /// The queue position of the song that is playing.
    pub playing: Option<usize>,
    /// Now playing's text and spacing relative to the albums page (config: `now_playing_scale`).
    pub np_scale: f32,
}

impl Env<'_> {
    /// The song that is playing.
    pub fn current(&self) -> Option<&Song> {
        self.playing.and_then(|p| self.queue.get(p))
    }
}

/// Paints an empty placeholder where a cover would be.
pub fn paint_placeholder(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
}

/// Minutes and seconds, as `3:07`.
pub fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Draws one line of text vertically centred at the left of `rect`, cut with "…" if it does not fit.
pub fn paint_text(ui: &Ui, rect: Rect, text: &str, size: f32, color: Color32) {
    let mut job = LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), color);
    job.wrap.max_width = rect.width().max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let at = Align2::LEFT_CENTER.align_size_within_rect(galley.size(), rect).min;
    ui.painter().galley(at, galley, color);
}

/// Draws a cover texture centred in `rect`, keeping its aspect ratio.
pub fn paint_cover(ui: &mut Ui, rect: Rect, tex: &egui::TextureHandle) {
    ui.put(rect, egui::Image::new(tex).fit_to_exact_size(rect.size()));
}

/// A keycap for a typed character, such as `f` or `?` (`shift` adds Shift), when egui knows the key.
pub fn shortcut(key: &str, shift: bool) -> Option<egui::KeyboardShortcut> {
    let key = egui::Key::from_name(&key.to_uppercase())?;
    Some(egui::KeyboardShortcut::new(if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE }, key))
}

/// A square cover (or a placeholder until it has loaded), `side` points wide.
pub fn draw_cover(ui: &mut Ui, cover: &crate::covers::Cover, side: f32, covers: &mut crate::covers::Covers) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    match covers.get(ui.ctx(), cover, 1024) {
        Some(tex) => paint_cover(ui, rect, &tex),
        None => paint_placeholder(ui, rect),
    }
}

/// How much of the growth of the text with the width of its column is kept (0 = a fixed size, 1 = full growth).
const GROWTH: f32 = 0.5;

/// The size of the text under the cover: the body size, growing with the width of the column it is in, times the config's
/// `now_playing_scale`. Now playing and the options pane use the same, so they match.
pub fn text_size(ui: &Ui, np_scale: f32) -> f32 {
    let base = egui::TextStyle::Body.resolve(ui.style()).size;
    (base + ((ui.available_width() / 30.0).clamp(base, 2.0 * base) - base) * GROWTH) * np_scale
}

/// The heading right under the cover: a title and a smaller subtitle, centred.
pub fn heading(ui: &mut Ui, size: f32, title: &str, subtitle: &str) {
    ui.add_space(size * 0.5);
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(RichText::new(title).size(size * 1.2).strong()).truncate());
        ui.add(egui::Label::new(RichText::new(subtitle).size(size * 0.85).weak()).truncate());
    });
}

/// A cover with something beside it: in a wide pane the cover is on the left and `details` fill the rest, in a tall one the
/// cover is on top and `details` are below (`details` is told which: true for the wide pane). Now playing and the options pane share it, so the cover is the same size.
pub fn cover_page(ui: &mut Ui, cover: &Cover, covers: &mut Covers, details: impl FnOnce(&mut Ui, bool)) {
    let avail = ui.available_size();
    if avail.x > avail.y {
        let side = avail.y.min(avail.x * 0.5);
        ui.horizontal_top(|ui| {
            draw_cover(ui, cover, side, covers);
            ui.add_space(6.0);
            ui.allocate_ui(vec2(ui.available_width(), avail.y), |ui| ui.vertical(|ui| details(ui, true)));
        });
    } else {
        let side = avail.x.min(avail.y * 0.55);
        ui.vertical_centered(|ui| draw_cover(ui, cover, side, covers));
        details(ui, false);
    }
}
