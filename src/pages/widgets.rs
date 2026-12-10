//! The pieces that look and behave alike wherever they appear: the key guide (the sort list, the options' actions), the
//! rows of a list (the queue, an item's details, the keybinds) and the inline text field (search, a new playlist).

use super::paint_text;
use egui::{Align, Color32, Id, Layout, Rect, Response, RichText, Sense, Ui, UiBuilder, vec2};
use fastframe_ui::{Input, Kbd, VirtualList, input_styles};

/// An entry of a key guide: the key that picks it, its name, and whether it is the current choice (underlined).
pub type Entry = (String, String, bool);

/// The height of a guide's line, in points.
const LINE_H: f32 = 28.0;
/// The width of a keycap around one character (FastFrame's keycaps are never narrower than this), in points.
const KEYCAP_W: f32 = 22.0;
/// The space between a keycap and its name: closer than the entries are to each other, so they read as one.
const KEY_GAP: f32 = 6.0;
/// The space between a guide's entries, in points.
const GAP: f32 = 20.0;
/// The size of a guide's names: that of FastFrame's inputs, so a guide reads like the search field.
pub const GUIDE_TEXT: f32 = 14.0;

/// A guide's entry, its name capitalized.
pub fn entry(key: &str, name: &str, current: bool) -> Entry {
    (key.to_string(), capitalized(name), current)
}

/// A label with a capital first letter, for the names of the sorts and the details.
pub fn capitalized(label: &str) -> String {
    let mut label = label.to_string();
    if let Some(first) = label.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    label
}

/// The width of a guide's entry: its keycap, the space after it, and its name.
fn entry_width(ui: &Ui, name: &str) -> f32 {
    let font = egui::FontId::proportional(GUIDE_TEXT);
    let name = ui.painter().layout_no_wrap(name.to_string(), font, Color32::WHITE);
    KEYCAP_W + KEY_GAP + name.size().x + 2.0
}

/// A key guide: the entries on a centred line, wrapping where the width ends. Returns the entry that was clicked.
pub fn guide(ui: &mut Ui, entries: &[Entry]) -> Option<usize> {
    let avail = ui.available_width();
    let widths: Vec<f32> = entries.iter().map(|e| entry_width(ui, &e.1)).collect();
    // As few lines as the entries fit on, shared evenly. Wrapped lines make a grid, centred as one block, so that the
    // keycaps line up: each column is as wide as its widest entry.
    let count = entries.len();
    let columns = |lines: usize| -> Vec<f32> {
        let per_line = count.div_ceil(lines.max(1));
        (0..per_line).map(|c| widths.iter().skip(c).step_by(per_line).copied().fold(0.0, f32::max)).collect()
    };
    let total = |columns: &[f32]| columns.iter().sum::<f32>() + GAP * columns.len().saturating_sub(1) as f32;
    let lines = (1..count).find(|&lines| total(&columns(lines)) <= avail).unwrap_or(count);
    let columns = columns(lines.max(1));
    let mut chosen = None;
    for first in (0..count).step_by(columns.len().max(1)) {
        let (row, _) = ui.allocate_exact_size(vec2(avail, LINE_H), Sense::hover());
        let mut x = row.center().x - total(&columns) / 2.0;
        for (n, column) in (first..count).zip(&columns) {
            let (key, name, current) = &entries[n];
            let rect = Rect::from_min_size(egui::pos2(x, row.top()), vec2(*column, LINE_H));
            x += column + GAP;
            let layout = Layout::left_to_right(Align::Center);
            let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(layout));
            child.spacing_mut().item_spacing.x = KEY_GAP;
            child.add(Kbd::new(key.to_uppercase()));
            let mut text = RichText::new(name).size(GUIDE_TEXT);
            if *current {
                text = text.underline();
            }
            let label = child.add(egui::Label::new(text).truncate().sense(Sense::click()));
            if label.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                chosen = Some(n);
            }
        }
    }
    chosen
}

/// The text of a list's rows: softer than full brightness.
pub fn soft(ui: &Ui) -> Color32 {
    ui.visuals().text_color().gamma_multiply(0.8)
}

/// A scrolling list of `len` rows for text of `size`.
pub fn rows(len: usize, size: f32) -> VirtualList<'static> {
    VirtualList::new(len).row_height(size * 2.0).scrollable(|s| s.auto_shrink(false))
}

/// One full-width row: a muted `lead` in a column `lead_w` wide, then `text`, cut to leave `trail_w` free at the right.
/// `background` fills the row. Returns the row and the free space.
pub fn row(
    ui: &mut Ui,
    size: f32,
    (lead, lead_w): (&str, f32),
    (text, color): (&str, Color32),
    trail_w: f32,
    background: Option<Color32>,
) -> (Response, Rect) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), size * 2.0), Sense::click());
    if let Some(fill) = background {
        ui.painter().rect_filled(rect, 0.0, fill);
    }
    let inner = rect.shrink2(vec2(size * 0.6, 0.0));
    let (text_left, trail_left) = (inner.left() + lead_w, inner.right() - trail_w);
    paint_text(ui, inner.with_max_x(text_left), lead, size, ui.visuals().weak_text_color());
    paint_text(ui, inner.with_min_x(text_left).with_max_x(trail_left), text, size, color);
    (response, inner.with_min_x(trail_left))
}

/// A list of pairs in the queue's rows. Details are a muted name and its value; with `keycaps`, a pair is a key and what
/// it does, shown the other way round: the action, then the keycap at the right. Rows without a value are left out.
pub fn list(ui: &mut Ui, pairs: &[(String, String)], size: f32, keycaps: bool) {
    let pairs: Vec<_> = pairs.iter().filter(|(_, v)| !v.is_empty()).collect();
    rows(pairs.len(), size).show(ui, |ui, i| {
        let (first, second) = pairs[i];
        let color = soft(ui);
        if keycaps {
            let (_, trail) = row(ui, size, ("", 0.0), (second, color), size * 6.0, None);
            let layout = Layout::right_to_left(Align::Center);
            ui.new_child(UiBuilder::new().max_rect(trail).layout(layout)).add(Kbd::new(first.as_str()));
        } else {
            row(ui, size, (first, size * 8.0), (second, color), 0.0, None);
        }
    });
}

/// A text field without a box, as wide as the space; it takes the keyboard when `focus` is set (once).
pub fn field(ui: &mut Ui, input: Input<'_>, id: Id, focus: &mut bool) -> Response {
    let shown = input.id(id).style(&input_styles::Inline).width(ui.available_width()).show(ui);
    if std::mem::take(focus) {
        Input::focus(ui.ctx(), id);
    }
    shown.response
}
