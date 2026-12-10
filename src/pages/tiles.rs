//! Fixed-size tiles (a keycap and a name) laid out over a rectangle: the sort list and the options use them.

use egui::{Align, Layout, Rect, RichText, Sense, Ui, UiBuilder, vec2};
use fastframe_ui::Kbd;

/// A tile: the key that picks it, its name, and whether it is drawn bold.
pub type Tile = (String, String, bool);

/// The width of a tile (a keycap and a name), in points.
pub const TILE_W: f32 = 120.0;
/// The height of a tile, in points.
pub const TILE_H: f32 = 32.0;

/// A label with a capital first letter, for the names of the sort tiles.
pub fn capitalized(label: &str) -> String {
    let mut label = label.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    label
}

/// The height of `n` tiles laid out across `width`.
pub fn tile_height(width: f32, n: usize) -> f32 {
    let cols = ((width / TILE_W).floor() as usize).clamp(1, n.max(1));
    n.div_ceil(cols) as f32 * TILE_H
}

/// Fixed-size tiles (a keycap and a name; bold when set) over `rect`, as many columns as fit, so a wide space gives one
/// row and a narrow one a single column. `spread` divides the free width evenly between the columns; without it the
/// tiles are packed together and centred. Either way they are centred vertically. Returns the tile that was clicked.
pub fn tiles_in(ui: &mut Ui, rect: Rect, tiles: &[Tile], spread: bool) -> Option<usize> {
    let cols = ((rect.width() / TILE_W).floor() as usize).clamp(1, tiles.len().max(1));
    let pitch = if spread { rect.width() / cols as f32 } else { TILE_W.min(rect.width()) };
    let left = if spread { rect.min.x } else { rect.center().x - pitch * cols as f32 / 2.0 };
    let top = rect.center().y - tiles.len().div_ceil(cols) as f32 * TILE_H / 2.0;
    let mut chosen = None;
    let mut inner = ui.new_child(UiBuilder::new().max_rect(rect));
    for (n, (key, name, bold)) in tiles.iter().enumerate() {
        let origin = egui::pos2(left + (n % cols) as f32 * pitch, top + (n / cols) as f32 * TILE_H);
        let tile = UiBuilder::new()
            .max_rect(Rect::from_min_size(origin, vec2(pitch, TILE_H)))
            .layout(Layout::left_to_right(Align::Center));
        inner.scope_builder(tile, |ui| {
            ui.add(Kbd::new(key.to_uppercase()));
            let text = RichText::new(name.as_str());
            let label =
                ui.add(egui::Label::new(if *bold { text.strong() } else { text }).truncate().sense(Sense::click()));
            if label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chosen = Some(n);
            }
        });
    }
    chosen
}
