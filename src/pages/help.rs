//! The keybinds, as a pane that takes Now playing's place like the options do, laid out the same way.

use super::widgets::list;
use super::{LIST_TEXT, text_size};
use crate::config::Keys;
use egui::Ui;

/// Draws the keybinds over the whole `ui`: the actions, each with its key at the right.
pub fn show(ui: &mut Ui, k: &Keys, np_scale: f32) {
    let rows = [
        (k.search.as_str(), "Search the albums or the songs"),
        (&k.sort, "Sort the albums or the songs"),
        (&k.options, "Options for the highlighted item (or the playing one)"),
        (&k.view, "Switch the view (split / single)"),
        (&k.help, "Show or close this list"),
        (&k.up, "Up"),
        (&k.down, "Down"),
        (&k.left, "Left"),
        (&k.right, "Right"),
        ("Enter", "Play the selected"),
        ("Space", "Play / pause"),
        ("Tab", "Switch the focus (now playing / albums)"),
        ("Esc", "Close, then clear the highlight"),
        ("Ctrl +", "Zoom in"),
        ("Ctrl -", "Zoom out"),
    ]
    // Typed characters show as capitals, as on the keys.
    .map(|(key, what)| (if key.len() == 1 { key.to_uppercase() } else { key.to_string() }, what.to_string()));
    let size = text_size(ui, np_scale) * LIST_TEXT;
    list(ui, &rows, size, true);
}
