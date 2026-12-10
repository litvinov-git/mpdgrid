# mpdgrid

A small, album-focused **MPD frontend** (a client, not a daemon) in Rust with a Qt Quick UI through Qt's own Rust binding,
**Qt Bridge** (`qtbridge`), TOML config. Built for one person's own use, on Linux/Hyprland. Repo:
`git@github.com:litvinov-git/mpdgrid.git`. `main` is the egui + FastFrame version; branch `qt` is this rewrite.

Read this file first, then `docs/<file>.md` for the file you are touching (one doc per source file, mirroring `src/`).
`ROADMAP.md` says what comes next: now fonts/cosmetics and playerctl (MPRIS), next playlists, later other backends.

## Build, run, test
```sh
cargo build --release          # binary: target/release/mpdgrid
cargo run --release            # needs a running MPD (default 127.0.0.1:6600)
cargo test --release           # 6 unit tests (cli, config, state)
cargo clippy --release         # keep it at zero warnings
cargo fmt                      # rustfmt.toml: 120 columns, compact style
```
- Needs Qt 6.10+ (`qtbase`, `qtdeclarative`, with `qmake` on `PATH`) and a C++ compiler. The first build takes about
  10 minutes (Qt Bridge compiles a lot of C++); later ones seconds.
- `~/.local/bin/mpdgrid` is a symlink to `target/release/mpdgrid` and `~/.local/share/applications/mpdgrid.desktop` launches
  it (both outside the repo). A release build on either branch replaces that binary; `CARGO_TARGET_DIR=target/qt` leaves it.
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
main.rs ── cli, config ── QApp ── app::Player (QObject: properties + slots) ◄── Main.qml
backend: worker thread (polls MPD, runs Cmds)    covers: loader threads + disk thumbnails
both publish to Player on the Qt thread through a QThreadHandle
```
- The UI never blocks on the network. `Main.qml` is the whole UI; Rust holds data, MPD and anything that is not visual.
- `library::load` runs once per connection: albums are **folders** (tags of each folder's first file). Not refreshed live.

## Conventions
- Minimal, modular, commented code; `///` on every item, `//!` on every module; keep clippy at zero; run `cargo fmt`.
- **Use what Qt already has** (controls, views, layouts, popups, shortcuts) before drawing or writing anything.
- Stock Fusion controls, dark palette set on the window, system fonts.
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
- Run with `env -u WAYLAND_DISPLAY -u DISPLAY QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1` and `XDG_CONFIG_HOME`,
  `XDG_STATE_HOME`, `XDG_CACHE_HOME` pointing at a scratch folder.
- Use a throwaway MPD (own config, db and playlist folders, `null` output, another port), not the user's.
- To drive it, add a temporary `TestCase { when: false }` with `import QtTest` to `Main.qml`, call it from a `Timer`
  (`keyClick`, `mouseClick`, `grabImage(win.contentItem.parent).save(...)`), and remove it afterwards.
- On the real desktop (only if the user is not using it): `hyprctl dispatch 'hl.dsp.exec_cmd("...")'` launches; capture
  only the app's window with `grim`.

## Decisions and gotchas learned
- Qt Bridge is QML only: no Qt Widgets. State reaches QML as `serde_json` values.
- A QML binding calling a slot depends on nothing by itself; read the property it follows first.
- A `Dialog` with a title in the scaled window logged an `implicitWidth` binding loop; the keybinds use a `Popup`.
- Zoom is one scaled `Item` (Qt Quick has no zoom factor).
- **mpd crate**: `listall` returns only paths; paths must be wrapped in `Song` (`library::at`); no `readpicture` (raw TCP in
  `covers::binary`); `shift` moves by position or id; `pl_push` creates a playlist.

## Known gaps and ideas
- `README.md`'s startup time was measured on the egui version; not measured for Qt.
- The Qt UI has only been run offscreen: not looked at on Hyprland, and touchpad scrolling is untried.
- The queue highlight goes to the top when the queue changes.
- Library is not refreshed while running; albums are folders; only the first 9 stored playlists are reachable in "add to";
  a playlist name MPD refuses is ignored silently.
- Planned work (MPRIS / media keys, playlists, other backends, Android) is in `ROADMAP.md` (written against the egui version).

## History (newest first, see `git log`)
Qt rewrite (branch `qt`). Before it, on `main`: options pane, focus/view model, search/sort/options keys, FastFrame
components, glow renderer.
