//! The layouts the app can show. Names in the config's `layouts` list and in the saved state.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    /// The album grid.
    Albums,
    /// The cover and the queue.
    NowPlaying,
    /// Both: Now playing takes the left half of a wide window, the top half of a tall one.
    Split,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Albums, Layout::NowPlaying, Layout::Split];
}

/// The layout `by` steps after `from` in `layouts` (wrapping); the first one if `from` is not listed.
pub fn step(layouts: &[Layout], from: Layout, by: i32) -> Layout {
    let i = layouts.iter().position(|l| *l == from).map_or(0, |i| i as i32);
    layouts[(i + by).rem_euclid(layouts.len() as i32) as usize]
}

#[cfg(test)]
mod tests {
    use super::{Layout::*, step};

    #[test]
    fn cycles_in_list_order_and_wraps() {
        let l = [Albums, Split];
        assert_eq!(step(&l, Albums, 1), Split);
        assert_eq!(step(&l, Split, 1), Albums);
        assert_eq!(step(&l, Albums, -1), Split);
        assert_eq!(step(&l, NowPlaying, 1), Split); // not listed: counts from the first
        assert_eq!(step(&[NowPlaying], NowPlaying, 1), NowPlaying);
    }
}
