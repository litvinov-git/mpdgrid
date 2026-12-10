# `src/app.rs`

The application: it owns the player connection, the two pages and everything the keys and the layout depend on.
It implements `eframe::App`.

## State (`App`)
| Field | Meaning |
| --- | --- |
| `view` | `View::Split` (both pages) or `View::Single` (one page). Saved in `state.toml`. |
| `focus` | The page the keys act on, always one of the two; in the single view also the page shown. Whether it has a highlighted item is the page's own (`Prompt::item`). |
| `albums`, `np` | The two pages' state (`albums::State`, `now_playing::State`). |
| `options`, `help` | The pane open in Now playing's place, if any: the options, or the keybinds. |
| `keys`, `mouse_focus`, `sides`, `now_playing_scale` | From the config. |
| `state`, `remember_zoom`, `zoom` | What is saved between runs. |

## One frame (`ui`)
1. `scrolling.apply` (FastFrame's wheel/touchpad tuning) and `remember_zoom` (saves Ctrl +/- unless the config sets a scale).
2. Snapshot of the player (`Backend::shared`): albums, queue, status, error, stored playlists. Build the `Env`.
3. Without a song there is only the album grid, so the focus is Albums.
   (`focus_side` does the same for the left and right binds; `seek` is what the left and right arrows do.)
4. `input`: every key event goes to `on_event`; then the keys we own are removed from egui's input (arrows,
   and every typed key while a pane is open) so widgets behind them do not react.
5. The playbar (bottom panel, no margin, no separator: its progress line is its top edge).
6. `pages`: lays out the page(s) or the pane and returns what a click on an option chose.
7. Carry out a chosen option (`run_option`); if a page answered an options request, open the options pane.

## Key routing (`on_event`)
In this order, first match wins:
1. The keybinds pane is open: only the help key and Esc (they close it).
2. Options are open: every key goes to `Options::handle`; a chosen action runs.
3. A move (`movement`: the arrows and Enter, plus the configured letters while no prompt takes letters). It goes to the
   focused page's `Prompt::nav`; a page without a highlight gets one first (`ensure_item`), and Enter then does no more.
4. The `view`, `help` and `options` keys. Space: play/pause, unless a text field has the keyboard. Esc with no prompt open:
   drop the focused page's highlight.
5. Anything else goes to the focused page (`page_handle`): search, sort, Esc inside a prompt, sort letters.

## Layout (`pages`)
- Split view with a song: Now playing (or a pane) in a panel sized and placed by `layout::now_playing` (`layout.md`), the
  albums in the central panel. `focus_under_pointer` focuses the page the pointer moves over (config `mouse_focus`).
- Otherwise one thing fills the window: the pane, Now playing (single view) or the albums.

## Gotchas
- `raw_input_hook` drops Tab, which egui would turn into keyboard-focus navigation between widgets.
- `playback` (next, previous, seek, Space) also works with a pane open, except for the letters `Options::takes`.
- `focus_under_pointer` does nothing while a search is being typed.
