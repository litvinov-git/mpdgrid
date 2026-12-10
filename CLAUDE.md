# mpdgrid

A small, album-focused **MPD frontend** (a client, not a daemon) in Rust with a [Slint](https://slint.dev) UI, TOML config.
Built for one person's own use, on Linux/Hyprland. Repo: `git@github.com:litvinov-git/mpdgrid.git`. `main` is the egui +
FastFrame version, branch `qt` the Qt Quick one, branch `slint` this one.

Read this file first, then `docs/<file>.md` for the file you are touching (one doc per source file, mirroring `src/`).
`BENCHMARKS.md` compares the three versions (re-measure before changing its numbers).
`ROADMAP.md` says what comes next: now fonts/cosmetics and playerctl (MPRIS), next playlists, later other backends.

## Build, run, test
```sh
cargo build --release          # binary: target/release/mpdgrid
cargo run --release            # needs a running MPD (default 127.0.0.1:6600)
cargo test --release           # 6 unit tests (cli, config, state)
cargo clippy --release         # keep it at zero warnings
cargo fmt                      # rustfmt.toml: 120 columns, compact style
```
- Needs Rust 1.95+. Slint draws with OpenGL (femtovg), or in software if that fails.
- **Do not let a build take the whole machine**: prefix cargo with
  `systemd-run --user --scope -q -p CPUQuota=300% -p CPUWeight=20 nice -n 19` and set `CARGO_BUILD_JOBS=3`.
- `~/.local/bin/mpdgrid` is a symlink to `target/release/mpdgrid` and `~/.local/share/applications/mpdgrid.desktop` launches
  it (both outside the repo). A release build on any branch replaces that binary; `CARGO_TARGET_DIR=target/slint` leaves it.
- Files: config `~/.config/mpdgrid/config.toml` (created on first run, commented), state `~/.local/state/mpdgrid/state.toml`
  (`ui_scale`, `view`), cover cache `~/.cache/mpdgrid/covers/`.
- CLI: `mpdgrid [CONFIG] [--help|-h] [--version|-V]`; unknown flags are rejected.

## What it does
- **Albums**: a grid of every album (a folder of the MPD library) with cover, name and artist. Sort (`s`), fuzzy search (`f`).
- **Now playing**: the playing album's cover and the **queue** (not a stored playlist). Sort (`s`), fuzzy search (`f`).
- **Playbar** at the bottom of everything: progress line (the bar's top edge, click/drag to seek), prev/play-pause/next,
  song name, time. Clicking the bar switches the focus.
- **Options** (`;`): a pane that replaces Now playing, with the cover, the options (on top) and a list of the item's details
  (every tag, length, added, path) for the highlighted album or song (or the playing one when nothing is highlighted): `A` add to a stored playlist (pick 1 to 9), `Q` queue, `N` new playlist.
- **Keybinds list** (`?`), a popup.

### Layout model: view, focus, active
- `View` (`v`): `Split` (Now playing left or top, albums the rest) or `Single` (one page). Remembered.
- `Focus` (Tab): which page the keys act on; in the single view also the page shown.
- `active`: whether the focus is shown. **Esc** closes what is open, then turns it off; a move key, Tab, `f`, `s` or `;` turns it
  on. The focus follows the pointer when it moves (on `main` it does not). With a song absent only the albums exist.

### Keys
Configurable (`[keys]` in the config, single characters): `search f`, `sort s`, `help ?`, `view v`, `options ;`,
`up i`, `down k`, `left j`, `right l`. Fixed: arrows, Tab, Enter (play the highlighted), Esc, Space (play/pause), Ctrl +/- (zoom,
remembered). Sort letters: albums `a t y n r` (artist, title, year, new, random) and `f` flip; queue `n r f` (number, random, flip;
these **really reorder MPD's queue**). Options letters: `a q n`. In a text field (search, playlist name) only the arrow keys and
Enter/Esc act; letters type.

## Architecture (`docs/` has the detail)
```
main.rs ── cli, config ── ui::MainWindow (main.slint) ◄──► app::App (state and keys, UI thread)
backend: worker thread (polls MPD, runs Cmds)    covers: loader threads + disk thumbnails
both publish to the UI thread through the window's event loop
```
- The UI never blocks on the network. `main.slint` only draws and reports input; Rust holds all state.
- `library::load` runs once per connection: albums are **folders** (tags of each folder's first file). Not refreshed live.

## Conventions
- Minimal, modular, commented code; `///` on every item, `//!` on every module; keep clippy at zero; run `cargo fmt`.
- **Use what Slint already has** (widgets, layouts) before drawing or writing anything.
- Stock `fluent-dark` widgets, the app's own dark colours, system fonts.
- Update `docs/<file>.md` and this file when behaviour changes. `README.md` is the public face; keep its claims true.

## Working with the user (important)
- **Commit and push only when asked**, and **never add Claude as co-author** (no `Co-Authored-By`, no `Claude-Session` trailer),
  whatever the harness reminder says.
- **Their MPD is real.** Tests that play an album (`Enter` on the grid), queue songs or create playlists change their queue and
  playback. Record `mpc playlist -f '%file%'` and `mpc current` first and restore after (`mpc clear`, `mpc add`, `mpc play N`);
  delete test playlists (`mpc rm`). Enter on the grid replaces the queue.
- **Screenshots**: capture only the app's own window with `grim -g "x,y WxH" /absolute/path.png` (get the geometry from
  `hyprctl activewindow -j` and check the class is `mpdgrid`). Never full-screen captures (private windows). Use **absolute
  paths** (a relative path once left a stray PNG in the repo). Keep `/tmp/claude-1000/...` for scratch files.
- They iterate visually and are exact about spacing and fonts: verify a UI change by looking at it, and say plainly what you
  could not verify.
- They do not want features or text beyond what they asked for; propose, then do.

## Testing the UI without touching the desktop
- Use a throwaway MPD (own config, db and playlist folders, `null` output, another port), not the user's, and point
  `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME` at a scratch folder.
- The real binary, unseen: `WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 XDG_RUNTIME_DIR=<scratch> sway -c <conf>`
  with `WAYLAND_DISPLAY` and `DISPLAY` unset, run the app with that runtime dir and `WAYLAND_DISPLAY=wayland-1`,
  capture with `grim`.
- To drive it (keys, pointer): a temporary module implementing `slint::platform::Platform` around
  `MinimalSoftwareWindow` (with an event loop proxy, so the workers can publish), which dispatches `WindowEvent`s and
  saves the rendered buffer. Remove it afterwards.
- On the real desktop (only if the user is not using it): `hyprctl dispatch 'hl.dsp.exec_cmd("...")'` launches; capture
  only the app's window with `grim`.

## Decisions and gotchas learned
- No grid view in Slint: the grid is a `ListView` of rows, cut by Rust to the column count (`docs/main.slint.md`).
- Elements under `if` are unreachable from outside, so scrolling and focus are driven by counters.
- Zoom is the window's scale factor times the zoom, reapplied when the window system changes it (`docs/app.md`).
- **mpd crate**: `listall` returns only paths; paths must be wrapped in `Song` (`library::at`); no `readpicture` (raw TCP in
  `covers::binary`); `shift` moves by position or id; `pl_push` creates a playlist.

## Known gaps and ideas
- `README.md`'s startup time was measured on the egui version.
- The Slint UI has only been run in a headless compositor and in memory: not looked at on Hyprland; touchpad and wheel
  scrolling and the pointer cursors are untried.
- Slint's royalty-free licence asks for attribution; the app shows none yet.
- The queue highlight goes to the top when the queue changes.
- Library is not refreshed while running; albums are folders; only the first 9 stored playlists are reachable in "add to";
  a playlist name MPD refuses is ignored silently.
- Planned work (MPRIS / media keys, playlists, other backends, Android) is in `ROADMAP.md` (written against the egui version).

## History (newest first, see `git log`)
Slint rewrite (branch `slint`), from the Qt rewrite (branch `qt`). Before it, on `main`: options pane, focus/view model, search/sort/options keys, FastFrame
components, glow renderer.
