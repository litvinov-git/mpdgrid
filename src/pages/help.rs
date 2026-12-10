//! The keybinds, as a pane that takes Now playing's place like the options do, laid out the same way.

use super::list_size;
use super::widgets::list;
use crate::config::Keys;
use egui::Ui;

/// Draws the keybinds over the whole `ui`: the actions, each with its key at the right.
pub fn show(ui: &mut Ui, k: &Keys, np_scale: f32) {
    let motion = k.motion.each_ref().map(|bind| bind.label()).join(" ");
    let rows = [
        (k.search.label(), "Search the albums or the songs"),
        (k.sort.label(), "Sort the albums or the songs"),
        (k.options.label(), "Options for the highlighted item (or the playing one)"),
        (k.view.label(), "Switch the view (split / single)"),
        (k.help.label(), "Show or close this list"),
        (motion.clone(), "Move: up, left, down, right"),
        (format!("Shift + {motion}"), "Focus the page that way"),
        (k.next.label(), "Next song"),
        (k.previous.label(), "Previous song"),
        ("Left arrow".into(), "Back 5 seconds"),
        ("Right arrow".into(), "Forward 5 seconds"),
        ("Enter".into(), "Play the selected"),
        ("Space".into(), "Play / pause"),
        ("Esc".into(), "Close, then clear the highlight"),
        ("Ctrl +".into(), "Zoom in"),
        ("Ctrl -".into(), "Zoom out"),
    ]
    .map(|(key, what)| (key, what.to_string()));
    let size = list_size(ui, np_scale);
    list(ui, &rows, size, true);
}
