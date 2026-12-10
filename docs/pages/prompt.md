# `src/pages/prompt.rs`

What the album grid and the queue have in common: the search field, the sort list and the highlight.

## `Prompt`
`mode` (`Idle`, `Search`, `Sort`), `query`, the highlight `selected`, and the moves, Enter and scroll flags waiting for the page.

- `handle(event, keys) -> Out`: `f` opens the search, `s` the sort list, Esc closes (a search also clears); in the sort list a
  letter comes back as `Out::Sort(char)` for the page to interpret.
- `nav(nav)`: records a move or Enter. `frame(len, cols) -> Frame` applies them: the new `selected`, `enter`, and `Frame::scroll`
  (to the top after a new search, to the highlight after a move).
- `field(ui, placeholder, salt)`: the search field (FastFrame `Input::search`, no box). A change resets the highlight and the
  scroll. `sort_list(ui, salt, tiles)`: a read-only "Sort by:" line and the tiles; returns the clicked tile.
- `close_after_play()`: Enter played the highlighted item; a search closes. `done_sorting()` closes the sort list.
- `ask_options` / `answer_options` / `take_target`: the options request (see `options.rs`).
- `takes_text()` is true while the search field has the keyboard (Space types a space; the move letters type letters).

## Notes
- Both pages hold a `Prompt`, so searching, sorting and moving behave identically on the grid and on the queue.
- The search text is cleared (and the list scrolled to the top) when the search closes.
