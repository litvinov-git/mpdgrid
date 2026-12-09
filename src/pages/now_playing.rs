//! Now playing: the album cover and the queue. Wide window: cover left, tracks right.
//! Tall window: cover on top, tracks below.

use super::{paint_cover, fmt_time, paint_placeholder, paint_text};
use crate::{backend::{Backend, Cmd}, covers::{Cover, Covers}, library::Album};
use egui::{RichText, Sense, Ui, vec2};
use fastframe_ui::VirtualList;
use mpd::Song;
use std::path::Path;

const SCALING: f32 = 0.5;

/// `cursor`: the queue row to mark while this page has the keyboard; `scroll` brings it into view.
pub fn show(ui: &mut Ui, albums: &[Album], queue: &[Song], current: &Song, scale: f32, cursor: Option<usize>, scroll: bool, covers: &mut Covers, backend: &Backend) {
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
            ui.allocate_ui(vec2(ui.available_width(), avail.y), |ui| ui.vertical(|ui| tracks(ui, queue, current, scale, cursor, scroll, backend)));
        });
    } else {
        let side = avail.x.min(avail.y * 0.55);
        ui.vertical_centered(|ui| draw_cover(ui, &cover, side, covers));
        tracks(ui, queue, current, scale, cursor, scroll, backend);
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
fn tracks(ui: &mut Ui, queue: &[Song], current: &Song, scale: f32, cursor: Option<usize>, scroll: bool, backend: &Backend) {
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

    let playing = current.place.map(|p| p.pos);
    let mut list = VirtualList::new(queue.len()).row_height(size * 2.0).scrollable(|s| s.auto_shrink(false));
    if let (true, Some(row)) = (scroll, cursor) {
        list = list.scroll_to(row, None);
    }
    list.show(ui, |ui, i| {
        let s = &queue[i];
        let title = s.title.clone().unwrap_or_else(|| s.file.rsplit('/').next().unwrap_or(&s.file).to_string());
        let len = s.duration.map_or(String::new(), |d| fmt_time(d.as_secs_f64()));
        if row(ui, size, i + 1, &title, &len, playing == Some(i as u32), cursor == Some(i)) {
            backend.send(Cmd::PlayPos(i as u32));
        }
    });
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
