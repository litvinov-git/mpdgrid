//! How the app is laid out: the view (split or one page at a time), which page has the focus, and the moves
//! the keys make.

use egui::Key;
use serde::{Deserialize, Serialize};

/// Whether Now playing and the albums share the window or take it one at a time. Saved between runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    /// Now playing takes the left half of a wide window, the top half of a tall one; the albums take the rest.
    Split,
    /// One page fills the window: the one with the focus.
    Single,
}

impl View {
    /// The other view.
    pub fn toggled(self) -> View {
        match self {
            View::Split => View::Single,
            View::Single => View::Split,
        }
    }
}

/// The page the keys act on (and, in the single view, the page shown).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Albums,
    NowPlaying,
}

impl Focus {
    /// The other page.
    pub fn toggled(self) -> Focus {
        match self {
            Focus::Albums => Focus::NowPlaying,
            Focus::NowPlaying => Focus::Albums,
        }
    }
}

/// Which way a motion goes: the arrows and the configured motion keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Left,
    Down,
    Right,
}

impl Direction {
    /// All four, in the order of the config's `motion` list.
    pub const ALL: [Direction; 4] = [Direction::Up, Direction::Left, Direction::Down, Direction::Right];

    /// The arrow key that points this way.
    pub fn arrow(self) -> Key {
        match self {
            Direction::Up => Key::ArrowUp,
            Direction::Left => Key::ArrowLeft,
            Direction::Down => Key::ArrowDown,
            Direction::Right => Key::ArrowRight,
        }
    }

    /// The move as (columns, rows).
    pub fn step(self) -> (i32, i32) {
        match self {
            Direction::Up => (0, -1),
            Direction::Left => (-1, 0),
            Direction::Down => (0, 1),
            Direction::Right => (1, 0),
        }
    }

    /// Leads to the first page of the split view (left of a wide window, top of a tall one), not the second.
    pub fn is_backward(self) -> bool {
        matches!(self, Direction::Up | Direction::Left)
    }
}

/// What the keyboard asks of a list: a move of the highlight, or Enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Move(Direction),
    Enter,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggles_flip_back() {
        assert_eq!(View::Split.toggled().toggled(), View::Split);
        assert_eq!(Focus::Albums.toggled(), Focus::NowPlaying);
    }
}
