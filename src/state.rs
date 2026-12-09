//! Small state the app remembers between runs (`~/.local/state/mpdgrid/state.toml` on Linux).

use crate::layout::Layout;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Default, Serialize, Deserialize)]
pub struct State {
    pub ui_scale: Option<f32>,
    /// The layout that was showing when the app last ran.
    pub layout: Option<Layout>,
}

fn path() -> Option<PathBuf> {
    Some(dirs::state_dir().or_else(dirs::data_local_dir)?.join("mpdgrid/state.toml"))
}

pub fn load() -> State {
    path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
}

pub fn save(state: &State) {
    let Some(p) = path() else { return };
    if let (Some(dir), Ok(text)) = (p.parent(), toml::to_string(state)) {
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(p, text);
    }
}

#[cfg(test)]
mod tests {
    use super::State;

    #[test]
    fn round_trip() {
        let text = toml::to_string(&State { ui_scale: Some(1.25), layout: Some(crate::layout::Layout::Split) }).unwrap();
        let back = toml::from_str::<State>(&text).unwrap();
        assert_eq!((back.ui_scale, back.layout), (Some(1.25), Some(crate::layout::Layout::Split)));
        assert_eq!(toml::from_str::<State>("").unwrap().ui_scale, None);
    }
}
