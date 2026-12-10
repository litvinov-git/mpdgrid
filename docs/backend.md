# `src/backend.rs`

The connection to MPD, on a worker thread. The UI reads `Shared` and sends `Cmd`s; it never blocks on the network.

## Types
- `Cmd`: `PlayAlbum(files)` (clears the queue, adds the files, plays), `PlayPos(pos)`, `Toggle`, `Next`, `Prev`,
  `Seek(secs)`, `Queue(files)` (append), `Playlist(name, files)` (add to a stored playlist; MPD makes it if it does not
  exist), `Order(ids)` (put the queue in this order of song ids; what plays keeps playing).
- `Shared`: `albums` (`Arc<Vec<Album>>`, loaded once per connection), `queue`, `playlists` (names), `status`, `error`.
- `Backend`: `shared` (an `Arc<Mutex<Shared>>`) and the command sender. `Backend::spawn(cfg, ctx)` starts the thread;
  `send(cmd)` queues a command.

## The worker
`session` connects, loads the library once (`library::load`) and the stored playlists, then loops: poll `status` (and the
queue when its version changed), publish, `ctx.request_repaint()`, then wait up to 300 ms for a command. Polling comes
**before** the wait so the first status arrives immediately (the window would otherwise be empty for 300 ms). On an error the
error is published, and it reconnects after 2 s.

`run` carries out one command. `Order` moves songs one by one (`shift` by id) until the queue matches the requested order.
`Playlist` ignores MPD's refusal of a name instead of dropping the connection.

## Notes
- The library is **not** refreshed while connected (a rescan needs a restart).
- Stored playlists are re-read after every `Playlist` command.
