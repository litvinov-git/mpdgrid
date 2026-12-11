# `src/layout.rs`

Where the pages go: the margins and the Now playing panel of the split view. What it must look like is in `UI.md` (section 3).

- `Sides { right, bottom }`: the sides Now playing takes in a wide / tall window (config `now_playing_right`,
  `now_playing_bottom`).
- `page(style, playbar)`: a page's frame, with `MARGIN` (15 pt) around it and none at the bottom above the playbar.
  The two pages of the split view each keep their margin where they meet (30 pt between them).
- `grid(style, playbar)`: the same for the album grid, less `albums::SPARE` on the right, in every view.
- `now_playing(style, avail, sides, keybinds)`: the panel (side and size) and its frame. The size is half the window, or
  less to fit the cover: in a wide window the width follows the height-limited cover (`MIN_SIDE_PANEL` at least; the
  keybinds keep the half), in a tall one the height follows the width-limited cover. Test: `the_panel_fits_its_cover`.
