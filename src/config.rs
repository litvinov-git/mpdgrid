//! TOML configuration: `~/.config/mpdgrid/config.toml` (or the path given as the first argument).

use crate::layout::Layout;
use serde::Deserialize;
use std::path::PathBuf;

/// mpdgrid's config, state and cache folders (`~/.config/mpdgrid`, `~/.local/state/mpdgrid`, `~/.cache/mpdgrid` on Linux).
pub fn dirs() -> Option<fastframe_dirs::Dirs> {
    fastframe_dirs::Dirs::platform("", "", "mpdgrid")
}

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
    /// The layouts Tab cycles through, in order. Leave one out to disable it.
    pub layouts: Vec<Layout>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            music_dir: dirs::audio_dir().unwrap_or_else(|| "~/Music".into()),
            mpd_addr: "127.0.0.1:6600".into(),
            ui_scale: None,
            now_playing_scale: 1.0,
            layouts: Layout::ALL.to_vec(),
        }
    }
}

const DEFAULT_FILE: &str = "\
# Same directory as music_directory in mpd.conf
music_dir = \"~/Music\"
mpd_addr = \"127.0.0.1:6600\"

# Whole-UI scale. Leave unset to remember the last scale used (Ctrl + / Ctrl -).
# ui_scale = 1.0

# Size of the Now playing text and spacing relative to the albums page.
now_playing_scale = 1.0

# Layouts that Tab cycles through, in order: \"albums\", \"now_playing\", \"split\".
# Remove one to disable it. The last layout used is remembered.
layouts = [\"albums\", \"now_playing\", \"split\"]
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
        if cfg.layouts.is_empty() {
            return Err(format!("{}: `layouts` must list at least one layout", path.display()));
        }
        cfg.ui_scale = cfg.ui_scale.map(|s| s.clamp(0.5, 4.0));
        cfg.now_playing_scale = cfg.now_playing_scale.clamp(0.25, 4.0);
        Ok(cfg)
    }
}

fn expand_home(p: PathBuf) -> PathBuf {
    match (p.strip_prefix("~"), dirs::home_dir()) {
        (Ok(rest), Some(home)) => home.join(rest),
        _ => p,
    }
}
