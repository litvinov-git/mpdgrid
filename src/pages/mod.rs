pub mod albums;
pub mod now_playing;
pub mod options;
pub mod prompt;

use egui::{Align2, Color32, FontId, Rect, Ui, text::LayoutJob};

/// Paints an empty placeholder where a cover would be.
pub fn paint_placeholder(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, 0.0, ui.visuals().faint_bg_color);
}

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
