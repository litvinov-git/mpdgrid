pub mod albums;
pub mod help;
pub mod now_playing;
pub mod options;
pub mod prompt;
pub mod widgets;

use crate::{
    covers::{Cover, Covers},
    library::Album,
    player::Track,
};
use egui::{Align2, Color32, FontId, Rect, RichText, Ui, text::LayoutJob, vec2};

/// How much bigger the song rows are when Now playing is wide (cover left, songs right): the column is tall and has room.
pub const WIDE_LIST: f32 = 1.25;

/// The text of the song rows (and of the details list) relative to the heading above them.
pub const LIST_TEXT: f32 = 0.92;

/// What the pages work from: the library, the queue, the stored playlists and what is playing.
pub struct Env<'a> {
    pub albums: &'a [Album],
    pub queue: &'a [Track],
    pub playlists: &'a [String],
    /// The queue position of the song that is playing.
    pub playing: Option<usize>,
    /// The pointer moved or clicked this frame and may take the focus (config: `mouse_focus`).
    pub pointed: bool,
    /// Now playing's text and spacing relative to the albums page (config: `now_playing_scale`).
    pub np_scale: f32,
}

impl Env<'_> {
    /// The song that is playing.
    pub fn current(&self) -> Option<&Track> {
        self.playing.and_then(|p| self.queue.get(p))
    }
}

/// Paints an empty placeholder where a cover would be.
fn paint_placeholder(ui: &Ui, rect: Rect) {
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

/// Draws a cover texture centred in `rect`, keeping its aspect ratio, or the placeholder while there is none.
pub fn paint_cover(ui: &mut Ui, rect: Rect, tex: Option<egui::TextureHandle>) {
    match tex {
        Some(tex) => {
            ui.put(rect, egui::Image::new(&tex).fit_to_exact_size(rect.size()));
        }
        None => paint_placeholder(ui, rect),
    }
}

/// A square cover (or a placeholder until it has loaded), `side` points wide.
pub fn draw_cover(ui: &mut Ui, cover: &crate::covers::Cover, side: f32, covers: &mut crate::covers::Covers) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let tex = covers.get(ui.ctx(), cover, 1024);
    paint_cover(ui, rect, tex);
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
        if !subtitle.is_empty() {
            ui.add(egui::Label::new(RichText::new(subtitle).size(size * 0.85).weak()).truncate());
        }
    });
}

/// The height a tall pane keeps free under the cover (the heading and about seven songs) by shrinking the cover.
const BELOW_COVER: f32 = 240.0;

/// The side of the cover on top of a tall pane `width` by `height`: a bit over half of the height, less when that would
/// crowd out the songs, never under 30%.
pub fn tall_cover(width: f32, height: f32) -> f32 {
    width.min(height * 0.55).min((height - BELOW_COVER).max(height * 0.3))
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
        let side = tall_cover(avail.x, avail.y);
        ui.vertical_centered(|ui| draw_cover(ui, cover, side, covers));
        details(ui, false);
    }
}
