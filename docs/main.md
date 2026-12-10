# `src/main.rs`

The entry point. It reads the command line and the config, then opens the window.

## What it does
1. `cli::parse` the arguments. `--help` and `--version` print and exit; an unknown flag or extra argument prints
   `mpdgrid: <error>` and `Try 'mpdgrid --help'.` and exits with status 2.
2. `config::Config::load` (a path given on the command line must exist; the default file is created on first run).
   A bad config prints `config error: ...` and exits with status 1.
3. `eframe::run_native` with a 1100x760 window titled `mpdgrid`. In the creation closure:
   - `theme::install` (fonts, colours, square corners),
   - the UI scale: `ui_scale` from the config, else the one saved in the state, else 1.0 (clamped to 0.5 to 4.0), applied
     with `set_zoom_factor`,
   - `App::new(Backend::spawn(cfg, ctx), &cfg, saved_state, scale)`.

## Notes
- eframe is built with the **glow** (OpenGL) renderer, not wgpu (see `Cargo.toml`): wgpu's Vulkan path left the window blank
  on Hyprland until the pointer moved.
- The module list at the top is the whole program: `app`, `backend`, `cli`, `config`, `covers`, `keyboard`, `layout`, `library`, `mpris`, `player`, `pages`,
  `playbar`, `state`, `theme`, `view`.
