# `crates/egui/src/pages/mod.rs`

Shared helpers for the pages, and the module list: `albums`, `help`, `now_playing`, `options`, `prompt`, `widgets`.

- `Env`: what the pages draw from: the library (`albums`), the `queue`, the stored `playlists`, the queue position that is
  `playing`, whether the pointer did something (`pointed`) and the `np_scale`; `current()` is the playing song. Built once per frame by the app.
- `cover_page(ui, cover, covers, details)`: a cover with something beside it: in a wide pane the cover is on the left and the
  details fill the rest, in a tall one the cover is on top. Now playing and the options pane both use it, so the cover is the
  same size in both. `text_size(ui, np_scale)` is the size of the text under the cover (the body size, as under the albums' covers,
  times `now_playing_scale`) and `heading(ui, np_scale, title, subtitle)` the centred title (bigger, growing with the width) and subtitle; both panes use them too.
- `draw_cover(ui, cover, side, px, sense, covers)`: a square cover, or a placeholder until it has loaded; the grid and
  the cover page both use it. `tall_cover(width, height)`: the size of the cover on top, which `layout.rs` fits the panel to.
- `paint_text` (one truncated line),
  `fmt_time` (`3:07`, `1:12:30` from an hour on; used for every time shown). Test: `hours_show_from_an_hour_on`.
- `cover_page` shrinks a tall pane's cover to keep `BELOW_COVER` points under it, but not below 30% of the height.
