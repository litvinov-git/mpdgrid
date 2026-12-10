# `src/app.rs`

The application: it owns the player connection, the two pages and everything the keys and the layout depend on.
It implements `eframe::App`.

## State (`App`)
| Field | Meaning |
| --- | --- |
| `view` | `View::Split` (both pages) or `View::Single` (one page). Saved in `state.toml`. |
| `focus` | The page the keys act on (`Focus::Albums` or `Focus::NowPlaying`). In the single view it is also the page shown. |
| `active` | Whether the focus is shown and takes the keys. Esc turns it off; a move key, Tab, `f`, `s`, `;` or the pointer entering the other pane turns it on. |
| `last_focus` | The focus on the previous frame, to notice when Now playing gets it (its cursor then starts on the playing song). |
| `tab` | Tab presses counted by `raw_input_hook` since the last frame. |
| `albums`, `np` | The two pages' state (`albums::State`, `now_playing::State`). |
| `options` | `Some(Options)` while the options pane is open. |
| `keys` | The configured single-character keybinds. |
| `help` | The keybinds list is open. |

## One frame (`ui`)
1. `scrolling.apply` (FastFrame's wheel/touchpad tuning) and `remember_zoom` (saves Ctrl +/- unless the config sets a scale).
2. Snapshot of the player (`Backend::shared`): albums, queue, status, error, stored playlists. Build the `Env`.
3. `switch_focus`: Tab toggles the focus (with the focus off it only turns it back on). Without a song there is only the
   album grid, so the focus is forced to Albums.
4. `input`: every key event goes to `on_event`; then the keys we own are removed from egui's input (arrows, the options
   key, and every typed key while options are open) so widgets behind them do not react.
5. The playbar (bottom panel, no margin, no separator: its progress line is its top edge).
6. `pages`: lays out the page(s) and returns what a click on an option chose.
7. Carry out a chosen option; if a page answered an options request, open the options pane (`Options::new(target)`);
   draw the keybinds list.

## Key routing (`on_event`)
In this order, first match wins:
1. The keybinds list is open: only the help key (closes it).
2. Options are open: every key goes to `Options::handle` (a letter, Esc, the options key); a chosen action runs.
3. Move keys: the arrow keys and Enter, plus the configured `up/down/left/right` letters (not while a prompt takes
   letters). They go to the focused page's `Prompt::nav`; with the focus off they only turn it back on (Enter does nothing).
4. `view` key: toggle the view. `help` key: open the list. `options` key: ask the focused page for the options of its
   highlighted item (or the playing one).
5. Space: play/pause, unless a text field has the keyboard.
6. Esc with no prompt open: turn the focus off.
7. Anything else goes to the focused page (`page_handle`): `f`, `s`, Esc inside a prompt, sort letters.

## Layout (`pages`)
- Split view with a song: Now playing in a left panel (a top panel in a tall window), half the size; the albums in the
  central panel. The options pane replaces Now playing's content. `follow_pointer` moves the focus to the pane the pointer
  moves into (not while a prompt is open in the current one, and the other pane's cursor keeps its place).
- Options open in the single view: the options pane fills the window.
- Single view: the focused page alone.
- The page frames have no bottom margin when a song is playing, so content runs down to the progress line.

## Gotchas
- `raw_input_hook` takes Tab before egui turns it into keyboard-focus navigation.
- `pointer.delta()` (not `is_moving()`) detects real pointer motion; a resting pointer must not take the focus back.
- Pointer-focus cannot be tested with `hyprctl` cursor warps (they do not reach the app as motion).
