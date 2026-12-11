//! Where the pages go: the margins around them and the size and side of the Now playing panel in the split view.

use crate::pages::{albums, tall_cover};
use egui::{Frame, Margin, Panel, Style, Vec2};

/// The space around the pages and between the two of them, in points.
const MARGIN: i8 = 15;

/// The narrowest a side panel gets when it is fitted to its cover: room for the song titles.
const MIN_SIDE_PANEL: f32 = 300.0;

/// Which sides Now playing takes in the split view (config).
#[derive(Clone, Copy, Default)]
pub struct Sides {
    /// On the right of a wide window, not the left.
    pub right: bool,
    /// At the bottom of a tall window, not the top.
    pub bottom: bool,
}

/// Whether Now playing is the left page of a wide window (the top one of a tall one).
pub fn now_playing_first(wide: bool, sides: Sides) -> bool {
    !if wide { sides.right } else { sides.bottom }
}

/// The frame of a page. With the playbar below, a page runs right down to its progress line.
pub fn page(style: &Style, playbar: bool) -> Frame {
    let bottom = if playbar { 0 } else { MARGIN };
    Frame::central_panel(style).inner_margin(Margin { bottom, ..Margin::same(MARGIN) })
}

/// The album grid's page frame: the grid leaves a little width unused (`albums::SPARE`), taken out of its right margin.
pub fn grid(style: &Style, playbar: bool) -> Frame {
    let mut frame = page(style, playbar);
    frame.inner_margin.right -= albums::SPARE as i8;
    frame
}

/// Now playing's panel in the split view of `avail` space, and its frame. Where its cover is limited by the other
/// dimension, the panel is no bigger than the cover and its margins, so that the gaps around the cover are even.
/// `keybinds`: the keybinds are shown in it, which have no cover and need the width.
pub fn now_playing(style: &Style, avail: Vec2, sides: Sides, keybinds: bool) -> (Panel, Frame) {
    let wide = avail.x > avail.y;
    let size = size(avail, sides, keybinds);
    let panel = match (wide, sides.right, sides.bottom) {
        (true, false, _) => Panel::left("now_playing"),
        (true, true, _) => Panel::right("now_playing"),
        (false, _, false) => Panel::top("now_playing"),
        (false, _, true) => Panel::bottom("now_playing"),
    };
    // The grid's margin alone parts the two pages, so that gap is no wider than the others.
    let mut frame = page(style, true);
    if wide {
        let margin = &mut frame.inner_margin;
        *(if sides.right { &mut margin.left } else { &mut margin.right }) = 0;
    } else if sides.bottom {
        // Against the playbar, the cover keeps its margin.
        frame.inner_margin.bottom = MARGIN;
    }
    (panel.exact_size(size).resizable(false).show_separator_line(false), frame)
}

/// The panel's width in a wide window, its height in a tall one: half, or less to fit the cover.
fn size(avail: Vec2, sides: Sides, keybinds: bool) -> f32 {
    let margin = f32::from(MARGIN);
    if avail.x > avail.y {
        // Cover on top of the songs: it is limited by the height, so the width follows it.
        let (half, height) = (avail.x / 2.0, avail.y - margin);
        if half - margin <= height && !keybinds {
            (tall_cover(half - margin, height) + margin).max(MIN_SIDE_PANEL).min(half)
        } else {
            half
        }
    } else {
        // Cover beside the songs: it is limited by half the width, so the height follows it.
        let (half, width) = (avail.y / 2.0, avail.x - 2.0 * margin);
        let around = if sides.bottom { 2.0 * margin } else { margin };
        if width > half - margin { half.min(width / 2.0 + around) } else { half }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;

    #[test]
    fn the_panel_fits_its_cover() {
        let sides = Sides::default();
        // Wide: narrower than half; the keybinds keep the half.
        assert!(size(vec2(1280.0, 720.0), sides, false) < 640.0);
        assert_eq!(size(vec2(1280.0, 720.0), sides, true), 640.0);
        // Tall: as high as the cover (half the width inside the margins) and its margin.
        assert_eq!(size(vec2(800.0, 1200.0), sides, false), 400.0);
        // Tall and narrow: the cover is on top of the songs, so the half stays.
        assert_eq!(size(vec2(400.0, 1200.0), sides, false), 600.0);
    }
}
