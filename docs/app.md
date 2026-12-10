# `src/app.rs`

`Player`, the one object QML sees (passed to `Main.qml` as the `backend` property). Nothing here is visual.

## Properties (published by the worker threads)
`albums` (JSON: dir, name, artist, year), `queue` (JSON: file, dir, title, artist, album, length), `status` (playing
queue position or -1, active, elapsed, duration), `playlists`, `error`, `coversReady` (a counter that goes up when a
thumbnail is written) and `setup` (zoom, view, `now_playing_scale` and keys, set once). Each has a `*_changed` signal.
The worker calls `set_*` through a `QThreadHandle`, on the Qt thread.

## Slots (what the UI asks)
- Lists: `grid(sort, reverse, seed, query)` gives indices into `albums`; `matches(query)` gives queue positions.
- `cover(path, size)`: the thumbnail's `file://` URL, or "" while it loads. `details(path)`: see `details.md`.
- Playback: `playAlbum`, `playPos`, `toggle`, `next`, `previous`, `seek`.
- `enqueue(path)`, `addToPlaylist(name, path)`, `reorder(letter)` (reorders MPD's real queue), `save(single, zoom)`.

A `path` is an album folder or a song file: `files` and `cover_of` tell them apart by looking it up in the library.

## Gotchas
- `Player::start` needs the `QApp` to exist already.
- Only `NoQmlElement` + `set_initial_object`: QML cannot create a `Player`.
