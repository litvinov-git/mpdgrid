pub mod albums;
pub mod now_playing;
pub mod options;
pub mod prompt;
pub mod tiles;

use crate::library::Album;
use egui::{Align2, Color32, FontId, Rect, Ui, text::LayoutJob};
use mpd::Song;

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
