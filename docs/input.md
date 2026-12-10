# `src/input.rs`

What the keyboard and the pointer do. The methods are `impl App` blocks, working on the fields `App` shares with the crate.
`input/keyboard.rs` (`input/keyboard.md`) says which key was pressed; this says what it means given what is open and
focused.

- `drop_unused(raw)`: removes Tab before egui turns it into keyboard-focus navigation between widgets.
- `input(ui, env, two_pages)`: every key event goes to `on_event`; then the keys we own are removed from egui's input
  (arrows, and every typed key while a pane is open) so widgets behind them do not react.
- `pointed(ui)`: the pointer did something this frame and `mouse_focus` is on (goes into `Env`).
- `focus_under_pointer`: focuses the page the pointer moves over; nothing while a search is being typed.
- `focus_side` (the left and right binds), `playback` (next, previous, seek, Space).

## Key routing (`on_event`)
In this order, first match wins:
1. The keybinds pane is open: only the help key and Esc (they close it).
2. Options are open: every key goes to `Options::handle`; a chosen action runs.
3. A move (`movement`: the arrows and Enter, plus the configured letters while no prompt takes letters). It goes to the
   focused page's `Prompt::nav`; a page without a highlight gets one first (`ensure_item`), and Enter then does no more.
4. The `view`, `help` and `options` keys. Space: play/pause, unless a text field has the keyboard. Esc with no prompt open:
   drop the focused page's highlight.
5. Anything else goes to the focused page (`page_handle`): search, sort, Esc inside a prompt, sort letters.

`playback` also works with a pane open, except for the letters `Options::takes`.
