# `src/app.rs`

`App`: everything behind the window, on the UI thread (a thread local; `app::with` reaches it). Focus, view, both pages,
the options, sorting, searching, the keys and the zoom live here. Nothing here draws.

## In and out
- The worker thread publishes through `set_library`, `set_queue`, `set_status`, `set_playlists`, `set_error`.
- The window's callbacks are connected in `wire`; every key press arrives in `key`, which says whether it was used
  (otherwise the text field gets it).
- `show_layout` writes the whole layout state to the window; `show_song` everything that depends on the playing song;
  `refresh_albums`/`refresh_queue` the lists.

A page's `shown` holds indices into the library or the queue, in display order. A `path` is an album folder or a song file.

## Zoom
Slint has no zoom factor, so the app sends the window a scale factor of `system scale x zoom` (`apply_zoom`). The window
system can set its own at any time (at startup, or on another monitor); `rescaled` then takes that as the new base and
applies the zoom again.

## Gotchas
- Setting window properties from inside a callback is fine, but `covers` has its own thread local: the window asks for
  covers while `App` is borrowed.
- `hovered` is called on every pointer movement, so it only acts on a change.
