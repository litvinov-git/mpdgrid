# `src/main.slint`

The whole window, in Slint. It is a **view**: it shows what `app.rs` sets and reports keys and clicks through callbacks.
No state of its own beyond what is drawing (dragging the progress line, the grid's column count).

## Pieces
- Structs `CellRow`/`Cell` (grid), `SongRow`, `Detail` (options rows and keybinds), `Choice` (a keycap and a name).
- Components `Tile`, `Heading`, `CoverPage` (cover with a column beside or under it), `PlayButton`.
- `MainWindow`: a `FocusScope` over two panes (side by side when wide), the playbar and the keybinds overlay.
- Stock widgets: `ListView`, `LineEdit`, `Slider`, with the `fluent-dark` style (`build.rs`).

## Grid
Slint has no grid view: the grid is a `ListView` of rows. `columns` follows the width (covers from 180 px) and is reported
to Rust (`columns-changed`), which cuts the shown albums into rows. It is reported again with every `reveal-token`,
because the first report can come before the callbacks are connected (without this the grid stayed at one column when
nothing was playing).

## Gotchas
- Elements under `if` cannot be reached from outside: lists scroll themselves when `reveal-token` goes up, and text
  fields take the keyboard when `focus-token` goes up.
- `capture-key-pressed` sees every key first, also in a text field; what `key` rejects reaches the field.
- A pane tells Rust about **any pointer movement** over it (`changed mouse-x/y`), which is how the focus follows.
- `changed` handlers run on the next turn of the event loop, not at once.
