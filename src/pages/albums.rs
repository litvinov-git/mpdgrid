//! Album grid: sort buttons, type-to-search, click an album to play it.

use super::{paint_cover, paint_placeholder};
use crate::{backend::{Backend, Cmd}, covers::Covers, library::{Album, Sort}};
use egui::{Event, Key, RichText, Sense, Ui, vec2};
use fastframe_ui::{Button, ButtonGroup, Scrollable};

/// Smallest cover edge; covers grow from here so the columns fill the whole width.
const MIN_COVER: f32 = 180.0;
/// Height under the cover: album name + artist line (~41) plus the empty space before the next row.
const TEXT_H: f32 = 48.0;

pub struct State {
    query: String,
    sort: Sort,
}

impl Default for State {
    fn default() -> Self {
        Self { query: String::new(), sort: Sort::Artist }
    }
}

pub fn show(ui: &mut Ui, st: &mut State, albums: &[Album], covers: &mut Covers, backend: &Backend) {
    type_to_search(ui, &mut st.query);

    ui.horizontal(|ui| {
        // One joined strip; the selected sort is the highlighted button.
        let mut selected = vec![Sort::ALL.iter().position(|s| *s == st.sort).unwrap_or(0)];
        let group = ButtonGroup::new()
            .buttons(Sort::ALL.iter().map(|s| if *s == st.sort { Button::primary(s.label()) } else { Button::new(s.label()) }))
            .selection(&mut selected)
            .show(ui);
        if let Some(i) = group.clicked {
            st.sort = Sort::ALL[i];
        }
        ui.add_space(8.0);
        let query = if st.query.is_empty() {
            RichText::new("type to search").size(18.0).weak()
        } else {
            RichText::new(&st.query).size(21.0)
        };
        ui.label(query);
    });
    ui.add_space(4.0);

    let terms: Vec<String> = st.query.to_lowercase().split_whitespace().map(String::from).collect();
    let mut list: Vec<&Album> = albums.iter().filter(|a| a.matches(&terms)).collect();
    st.sort.apply(&mut list);

    let gap = ui.spacing().item_spacing.x;
    let width = ui.available_width() - ui.spacing().scroll.allocated_width();
    let cols = ((width + gap) / (MIN_COVER + gap)).floor().max(1.0) as usize;
    let side = ((width - gap * (cols - 1) as f32) / cols as f32).floor().max(1.0);
    let rows = list.len().div_ceil(cols);
    // Only the rows in view are laid out: skip down to the first visible one and stop after the last.
    let pitch = side + TEXT_H + ui.spacing().item_spacing.y;
    Scrollable::vertical().auto_shrink(false).show_viewport(ui, |ui, view| {
        let first = ((view.min.y / pitch).floor().max(0.0) as usize).min(rows);
        let last = ((view.max.y / pitch).ceil().max(0.0) as usize).min(rows);
        ui.set_height((rows as f32 * pitch - ui.spacing().item_spacing.y).max(0.0));
        ui.add_space(first as f32 * pitch);
        for r in first..last {
            ui.horizontal_top(|ui| {
                for a in list.iter().skip(r * cols).take(cols) {
                    if cell(ui, a, side, covers) {
                        backend.send(Cmd::PlayAlbum(a.files.clone()));
                    }
                }
            });
        }
    });
}

fn cell(ui: &mut Ui, a: &Album, side: f32, covers: &mut Covers) -> bool {
    let mut clicked = false;
    ui.allocate_ui(vec2(side, side + TEXT_H), |ui| ui.vertical(|ui| {
        // allocate_ui only keeps the size the content used, so force the full cell height.
        ui.set_min_size(vec2(side, side + TEXT_H));
        ui.spacing_mut().item_spacing.y = 0.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(side, side), Sense::click());
        match covers.get(ui.ctx(), &a.cover, thumb_px(ui, side)) {
            Some(tex) => paint_cover(ui, rect, &tex),
            None => paint_placeholder(ui, rect),
        }
        if resp.hovered() {
            ui.painter().rect_stroke(rect, 0.0, ui.visuals().widgets.hovered.fg_stroke, egui::StrokeKind::Inside);
        }
        clicked = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        ui.add_space(6.0); // air between the cover and the album name
        ui.add(egui::Label::new(RichText::new(&a.name).strong()).truncate());
        let sub = if a.year.is_empty() { a.artist.clone() } else { format!("{} · {}", a.artist, a.year) };
        ui.add(egui::Label::new(RichText::new(sub).weak()).truncate());
    }));
    clicked
}

/// No text field: typed characters go straight into the query.
fn type_to_search(ui: &Ui, query: &mut String) {
    ui.input(|i| {
        for e in &i.events {
            match e {
                Event::Text(t) => query.push_str(t),
                Event::Key { key: Key::Backspace, pressed: true, .. } => {
                    query.pop();
                }
                Event::Key { key: Key::Escape, pressed: true, .. } => query.clear(),
                _ => {}
            }
        }
    });
}

/// Thumbnail resolution for an on-screen edge, in 128 px steps so resizing reuses cached files.
fn thumb_px(ui: &Ui, side: f32) -> u32 {
    ((side * ui.pixels_per_point() / 128.0).ceil() as u32).clamp(2, 8) * 128
}
