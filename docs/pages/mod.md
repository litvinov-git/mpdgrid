# `src/pages/mod.rs`

Shared helpers for the pages, and the module list: `albums`, `now_playing`, `options`, `prompt`, `tiles`.

- `Env`: what the pages draw from: the library (`albums`), the `queue`, the stored `playlists`, the queue position that is
  `playing` and the `np_scale`; `current()` is the playing song. Built once per frame by the app.
- `draw_cover(ui, cover, side, covers)`: a square cover, or a placeholder until it has loaded.
- `paint_cover` (a texture, keeping its aspect ratio), `paint_placeholder`, `paint_text` (one truncated line),
  `fmt_time` (`3:07`), `shortcut(key, shift)` (a keycap for a typed character, for the keybinds list).
