# `src/pages/tiles.rs`

Fixed-size tiles (a keycap and a name) laid out over a rectangle. The sort list and the options use them.

- `Tile = (key, name, bold)`; `TILE_W` 120 pt and `TILE_H` 32 pt.
- `tiles_in(ui, rect, tiles, spread) -> Option<usize>`: as many columns as fit the width, so a wide space gives one row and a
  narrow one a single column; always centred vertically. `spread` divides the free width evenly between the columns (the sort
  list); without it the tiles are packed as tightly as their names allow (the width of each is measured) and the group is
  centred on the rectangle, so it sits exactly under a centred title (the options). Returns the clicked tile.
- `tile_height(width, n)`: the height `n` tiles need at that width.
- `capitalized(label)`: a capital first letter (the sort names; playlist names are never altered).
- The keycaps are FastFrame's `Kbd`.
