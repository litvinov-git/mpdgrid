# `src/pages/mod.rs`

Shared helpers for the pages, and the module list: `albums`, `help`, `now_playing`, `options`, `prompt`, `widgets`.

- `WIDE_LIST` (1.25): how much bigger the song rows are when Now playing is wide (cover left, songs right).
- `LIST_TEXT` (0.92): the size of the song rows and of the details list relative to the heading above them.
- `Env`: what the pages draw from: the library (`albums`), the `queue`, the stored `playlists`, the queue position that is
  `playing` and the `np_scale`; `current()` is the playing song. Built once per frame by the app.
- `cover_page(ui, cover, covers, details)` (the closure is told whether the pane is wide): a cover with something beside it: in a wide pane the cover is on the left and the
  details fill the rest, in a tall one the cover is on top. Now playing and the options pane both use it, so the cover is the
  same size in both. `text_size(ui, np_scale)` is the size of the text under the cover (the body size growing with the column's
  width, times `now_playing_scale`) and `heading(ui, size, title, subtitle)` the centred title and subtitle; both panes use them too.
- `draw_cover(ui, cover, side, covers)`: a square cover, or a placeholder until it has loaded.
- `paint_cover` (a texture, keeping its aspect ratio, or the placeholder), `paint_text` (one truncated line),
  `fmt_time` (`3:07`).
- `cover_page` shrinks a tall pane's cover to keep `BELOW_COVER` points under it, but not below 30% of the height.
