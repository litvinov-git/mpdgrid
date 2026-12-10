//! Bottom bar shown on every page: seekable progress line, play/pause and the song name.
//! Clicking the song name opens / closes the Now playing page.

use crate::{
    backend::{Backend, Cmd},
    pages::{fmt_time, paint_text},
};
use egui::{Align, Color32, Layout, Pos2, Rect, Sense, Shape, Stroke, TextStyle, Ui, pos2, vec2};
use fastframe_ui::Slider;
use mpd::{Song, State as Play, Status};

/// The height of the row of controls.
const ROW_H: f32 = 36.0;
/// The width kept for the time on the right.
const TIME_W: f32 = 110.0;
/// How far the song name is nudged up so it looks centred next to the icons.
const NAME_LIFT: f32 = 2.0;

/// The playbar's own state.
#[derive(Default)]
pub struct State {
    /// Position (seconds) while the user is dragging the progress line.
    drag: Option<f32>,
}

/// Returns true when the song name was clicked.
pub fn show(ui: &mut Ui, st: &mut State, status: &Status, song: &Song, backend: &Backend) -> bool {
    let total = status.duration.map_or(0.0, |d| d.as_secs_f32());
    let elapsed = status.elapsed.map_or(0.0, |d| d.as_secs_f32());
    let pos = st.drag.unwrap_or(elapsed);

    // The progress line is the bar's top edge, across the whole width; the controls sit below it.
    progress(ui, st, pos, total, backend);

    let mut open = false;
    egui::Frame::NONE.inner_margin(egui::Margin::symmetric(8, 2)).show(ui, |ui| {
        ui.horizontal(|ui| {
            if icon_button(ui, Icon::Prev, false).on_hover_text("Previous").clicked() {
                backend.send(Cmd::Prev);
            }
            let (icon, tip) = if status.state == Play::Play { (Icon::Pause, "Pause") } else { (Icon::Play, "Play") };
            if icon_button(ui, icon, true).on_hover_text(tip).clicked() {
                backend.send(Cmd::Toggle);
            }
            if icon_button(ui, Icon::Next, false).on_hover_text("Next").clicked() {
                backend.send(Cmd::Next);
            }
            ui.add_space(8.0);
            let w = (ui.available_width() - TIME_W).max(0.0);
            open = name(ui, &song_name(song), w);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} / {}", fmt_time(pos as f64), fmt_time(total as f64)))
                        .monospace()
                        .weak(),
                );
            });
        })
    });
    open
}

/// The seek bar: FastFrame's slider, drawn so that its bar is the playbar's top edge.
fn progress(ui: &mut Ui, st: &mut State, pos: f32, total: f32, backend: &Backend) {
    // FastFrame's slider is taller than its bar, so draw it starting higher: the bar itself then sits on the top edge.
    let metrics = fastframe_ui::tokens(ui.ctx()).shape.metrics.slider;
    let lift = (metrics.track - metrics.bar) / 2.0;
    let width = ui.available_width();
    let origin = ui.cursor().min;
    // Only the part of the slider below the edge is kept in the layout; the rest overlaps what is above.
    ui.allocate_space(vec2(width, metrics.track - lift));
    let area = Rect::from_min_size(origin - vec2(0.0, lift), vec2(width, metrics.track));
    // A child that reserves no room in the bar, so the overlap does not make the bar taller. It is drawn on top of the
    // pages (their layer comes later), so the thumb is not cut off where it rises above the edge.
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("seek"));
    let mut child = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(area));
    child.set_clip_rect(area);
    // Click or drag to seek; the seek is sent once the pointer is let go.
    let mut value = pos.min(total);
    let slider = Slider::new(&mut value, 0.0..=total.max(1.0))
        .length(width)
        .thumb_on_hover(true)
        .disabled(total <= 0.0)
        .label("Position");
    let resp = child.add(slider);
    if resp.changed() {
        st.drag = Some(value);
    }
    if Slider::committed(&resp)
        && let Some(secs) = st.drag.take()
    {
        backend.send(Cmd::Seek(secs as f64));
    }
}

/// A click target `w` wide with the name truncated to fit.
fn name(ui: &mut Ui, text: &str, w: f32) -> bool {
    let resp = ui.allocate_response(vec2(w, ROW_H), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let color = if resp.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
    let size = TextStyle::Body.resolve(ui.style()).size * 1.2;
    // The line box sits low next to the icons, so nudge the text up to look centred.
    paint_text(ui, resp.rect.shrink2(vec2(8.0, 0.0)).translate(vec2(0.0, -NAME_LIFT)), text, size, color);
    resp.clicked()
}

/// "Title — Artist", or just the title (the file name without a title tag).
fn song_name(s: &Song) -> String {
    let title = s.title.clone().unwrap_or_else(|| s.file.rsplit('/').next().unwrap_or(&s.file).to_string());
    match &s.artist {
        Some(a) => format!("{title} — {a}"),
        None => title,
    }
}

/// The icons of the three buttons.
#[derive(Clone, Copy)]
enum Icon {
    Prev,
    Play,
    Pause,
    Next,
}

/// Square icon button drawn with shapes, so it needs no icon font. `filled` is the main (play/pause) button.
fn icon_button(ui: &mut Ui, icon: Icon, filled: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ROW_H, ROW_H), Sense::click());
    let v = ui.visuals();
    let (bg, fg) = match (filled, resp.hovered()) {
        (true, false) => (Some(v.text_color()), v.window_fill),
        (true, true) => (Some(v.strong_text_color()), v.window_fill),
        (false, true) => (Some(v.widgets.hovered.bg_fill), v.strong_text_color()),
        (false, false) => (None, v.text_color()),
    };
    if let Some(bg) = bg {
        ui.painter().rect_filled(rect, 0.0, bg);
    }
    paint_icon(ui, rect, icon, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws an icon with plain shapes, so no icon font is needed.
fn paint_icon(ui: &Ui, rect: Rect, icon: Icon, color: Color32) {
    let (c, h) = (rect.center(), rect.height() * 0.2); // h: half the icon height
    let tri = |tip: Pos2, base_x: f32| {
        Shape::convex_polygon(vec![pos2(base_x, c.y - h), tip, pos2(base_x, c.y + h)], color, Stroke::NONE)
    };
    let bar =
        |x: f32, w: f32| Shape::rect_filled(Rect::from_min_max(pos2(x, c.y - h), pos2(x + w, c.y + h)), 0.0, color);
    let shapes = match icon {
        Icon::Play => vec![tri(pos2(c.x + h, c.y), c.x - h * 0.8)],
        Icon::Pause => vec![bar(c.x - h * 0.8, h * 0.6), bar(c.x + h * 0.2, h * 0.6)],
        Icon::Prev => vec![bar(c.x - h, h * 0.3), tri(pos2(c.x - h * 0.6, c.y), c.x + h)],
        Icon::Next => vec![bar(c.x + h * 0.7, h * 0.3), tri(pos2(c.x + h * 0.6, c.y), c.x - h)],
    };
    ui.painter().extend(shapes);
}
