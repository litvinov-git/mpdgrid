//! TOML configuration: `~/.config/mpdgrid/config.toml` (or the path given as the first argument).

use crate::keyboard;
use serde::Deserialize;
use std::path::PathBuf;

/// mpdgrid's config, state and cache folders (`~/.config/mpdgrid`, `~/.local/state/mpdgrid`, `~/.cache/mpdgrid` on Linux).
pub fn dirs() -> Option<fastframe_dirs::Dirs> {
    fastframe_dirs::Dirs::platform("", "", "mpdgrid")
}

/// Single-character keybinds, matched by key (`keyboard.rs`). The arrow keys, Tab, Enter and Escape always work as well.
#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct Keys {
    /// Opens the search field on the album grid.
    pub search: String,
    /// Opens the sort list on the album grid.
    pub sort: String,
    /// Shows the list of keybinds.
    pub help: String,
    /// Switches between the split view and one page at a time.
    pub view: String,
    /// Opens the options (add to a playlist, queue, new playlist) of the highlighted item.
    pub options: String,
    /// Move up, down, left and right, like the arrow keys.
    pub up: String,
    pub down: String,
    pub left: String,
    pub right: String,
}

impl Default for Keys {
    fn default() -> Self {
        let key = |k: &str| k.to_string();
        Self {
            search: key("f"),
            sort: key("s"),
            help: key("?"),
            view: key("v"),
            options: key(";"),
            up: key("i"),
            down: key("k"),
            left: key("j"),
            right: key("l"),
        }
    }
}

impl Keys {
    /// Every key must be one character that a key types, and no two may be the same.
    fn check(&self) -> Result<(), String> {
        let all = [
            ("search", &self.search),
            ("sort", &self.sort),
            ("help", &self.help),
            ("view", &self.view),
            ("options", &self.options),
            ("up", &self.up),
            ("down", &self.down),
            ("left", &self.left),
            ("right", &self.right),
        ];
        for (name, key) in all {
            if key.chars().count() != 1 || key.chars().any(char::is_control) {
                return Err(format!("keys.{name} must be a single character, not {key:?}"));
            }
            if keyboard::key(key).is_none() {
                return Err(format!("keys.{name} must be a Latin letter, a digit or punctuation, not {key:?}"));
            }
        }
        for (i, (a, ka)) in all.iter().enumerate() {
            if let Some((b, _)) = all[i + 1..].iter().find(|(_, kb)| kb == ka) {
                return Err(format!("keys.{a} and keys.{b} must be different"));
            }
        }
        Ok(())
    }
}

/// The settings from `config.toml`. Every field has a default, and unknown keys (such as the old `layouts`) are ignored.
#[derive(Clone, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Must be the same directory as `music_directory` in mpd.conf (used to find cover images).
    pub music_dir: PathBuf,
    pub mpd_addr: String,
    /// Whole-UI scale (1.0 = normal). When unset, the last scale used (Ctrl +/-) is remembered.
    pub ui_scale: Option<f32>,
    /// Size of the Now playing text and spacing relative to the albums page (1.0 = same as now).
    pub now_playing_scale: f32,
    /// Whether the pointer focuses the panel and highlights the item it moves over. Off, only the keys do.
    pub mouse_focus: bool,
    /// In a wide window the split view puts Now playing on the right, not the left.
    pub now_playing_right: bool,
    /// In a tall window the split view puts Now playing at the bottom, not the top.
    pub now_playing_bottom: bool,
    pub keys: Keys,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            music_dir: dirs::audio_dir().unwrap_or_else(|| "~/Music".into()),
            mpd_addr: "127.0.0.1:6600".into(),
            ui_scale: None,
            now_playing_scale: 1.0,
            mouse_focus: true,
            now_playing_right: false,
            now_playing_bottom: false,
            keys: Keys::default(),
        }
    }
}

/// The file written on the first run (commented, with the defaults).
const DEFAULT_FILE: &str = "\
# Same directory as music_directory in mpd.conf
music_dir = \"~/Music\"
mpd_addr = \"127.0.0.1:6600\"

# Whole-UI scale. Leave unset to remember the last scale used (Ctrl + / Ctrl -).
# ui_scale = 1.0

# Moving the mouse over a panel or an item focuses it. Set to false to focus with the keys only (clicks still play).
# mouse_focus = true

# The side Now playing takes in the split view: left or (true) right in a wide window, top or (true) bottom in a tall one.
# now_playing_right = false
# now_playing_bottom = false

# Size of the Now playing text and spacing relative to the albums page.
now_playing_scale = 1.0

# Single characters. The arrow keys, Tab, Enter and Escape always work as well.
[keys]
search = \"f\"  # filter the albums
sort = \"s\"    # choose the order of the albums
help = \"?\"    # list the keybinds
view = \"v\"    # switch between the split view and one page at a time
options = \";\" # add the highlighted album or song to a playlist or the queue
up = \"i\"      # move, like the arrow keys
down = \"k\"
left = \"j\"
right = \"l\"
";

impl Config {
    /// Loads the file at `explicit`, which must exist, or the default one, which is created if missing.
    pub fn load(explicit: Option<PathBuf>) -> Result<Self, String> {
        let path = match explicit {
            Some(path) if !path.exists() => return Err(format!("{}: no such file", path.display())),
            Some(path) => path,
            None => {
                let path = dirs().map(|d| d.config).unwrap_or_default().join("config.toml");
                if !path.exists() {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let _ = std::fs::write(&path, DEFAULT_FILE);
                }
                path
            }
        };
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut cfg: Config = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        cfg.music_dir = expand_home(cfg.music_dir);
        cfg.keys.check().map_err(|e| format!("{}: {e}", path.display()))?;
        cfg.ui_scale = cfg.ui_scale.map(|s| s.clamp(0.5, 4.0));
        cfg.now_playing_scale = cfg.now_playing_scale.clamp(0.25, 4.0);
        Ok(cfg)
    }
}

/// Replaces a leading `~` with the home folder.
fn expand_home(p: PathBuf) -> PathBuf {
    match (p.strip_prefix("~"), dirs::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_is_valid() {
        let cfg: Config = toml::from_str(DEFAULT_FILE).unwrap();
        assert!(cfg.keys.check().is_ok());
        assert_eq!((cfg.keys.search.as_str(), cfg.keys.help.as_str()), ("f", "?"));
    }

    #[test]
    fn keys_must_be_single_distinct_characters() {
        let with = |f: fn(&mut Keys)| {
            let mut keys = Keys::default();
            f(&mut keys);
            keys.check()
        };
        assert!(Keys::default().check().is_ok());
        assert!(with(|k| k.search = "ff".into()).is_err());
        assert!(with(|k| k.search = String::new()).is_err());
        assert!(with(|k| k.search = "ф".into()).is_err());
        assert!(with(|k| k.sort = "f".into()).is_err());
        assert!(with(|k| k.up = "v".into()).is_err());
        assert!(with(|k| k.search = "/".into()).is_ok());
    }

    #[test]
    fn an_old_config_with_layouts_still_loads() {
        let cfg: Config = toml::from_str("layouts = [\"albums\", \"split\"]\nnow_playing_scale = 1.2\n").unwrap();
        assert_eq!(cfg.now_playing_scale, 1.2);
    }
}
