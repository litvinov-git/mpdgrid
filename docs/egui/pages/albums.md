# `crates/egui/src/pages/albums.rs`

The album grid.

## State
`State { prompt: Prompt, sort, reverse, seed, played }` (`played` tells the app the queue was replaced). `handle(event, keys)` passes an event to the prompt. `sort(letter)` applies a sort
letter, typed or clicked (`a`, `t`, `y`, `n`, `r`; `i` inverts), and closes the sort list; a new sort undoes the inversion, and
`Random` reshuffles.

## `show(ui, state, focused, env, covers, backend)`
1. The search field and the sort list, drawn above the grid only while open (`Prompt::controls`).
2. The list: every album in the sort order, or, with a search, the fuzzy matches best first.
3. The columns: as many as fit `MIN_COVER` (180 pt); the covers are then stretched to fill the row, less `SPARE` (2 pt): FastFrame counts the columns again
   from the width inside its scroll area, which can be slightly narrower and would drop a column on an exact fit.
4. `Prompt::frame` gives the highlight, whether Enter was pressed and where to scroll. Enter plays the highlighted album
   (`Cmd::PlayAlbum`) and closes a search. The options request, if any, is answered here: the highlighted album when the
   grid has the keyboard, else the album of the playing song.
5. `VirtualList::grid` (FastFrame) lays out only the rows in view; `cell` draws one cover with its name and artist and the
   hover-coloured outline on the highlighted one.

## Details
- The grid uses one gap for rows and columns, so the cell height is shortened by (gap - item spacing) to keep the row pitch
  the text height (`TEXT_H`) was tuned for.
- Thumbnails come in 128 px steps (`thumb_px`).
- The sort list's letters are fixed here; the search/sort/options keys come from `[keys]`.
