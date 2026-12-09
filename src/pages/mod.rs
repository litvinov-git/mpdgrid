pub mod albums;
pub mod now_playing;

use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, Ui, pos2, text::LayoutJob, vec2};

/// Paints a texture centred in `rect`, keeping its aspect ratio.
pub fn paint_cover(ui: &Ui, rect: Rect, tex: &egui::TextureHandle) {
    let s = tex.resolution_vec2();
    let size = s * (rect.width() / s.x).min(rect.height() / s.y);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(tex.id(), Rect::from_center_size(rect.center(), size), uv, egui::Color32::WHITE);
}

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

fn rule_stroke(ui: &Ui) -> Stroke {
    Stroke::new(2.0, ui.visuals().widgets.noninteractive.bg_stroke.color)
}

/// Full-width horizontal dividing line.
pub fn hrule(ui: &mut Ui) {
    ui.add_space(2.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 2.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, rule_stroke(ui));
    ui.add_space(2.0);
}

/// Vertical dividing line of the given height.
pub fn vrule(ui: &mut Ui, height: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(2.0, height), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), rule_stroke(ui));
}
