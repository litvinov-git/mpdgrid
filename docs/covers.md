# `src/covers.rs`

Album covers, loaded in the background so scrolling never waits for the disk or the network.

## Pipeline
`Covers::get(cover, size)` returns the thumbnail file if it is on disk, otherwise queues a job and returns `None`
(QML shows the empty square). Four worker threads (`WORKERS`) take jobs **last-in first-out**, so what just scrolled into view loads
first. A job (`load`):
1. the thumbnail on disk (`~/.cache/mpdgrid/covers/<hash>.jpg`), else
2. the source: an image file in the album folder (`library::find_cover`), else the track's embedded art via MPD
   `readpicture`, else MPD `albumart`; decoded and downscaled to `size`, then written to the disk cache
   (write to a temporary name, then rename).

A finished worker tells `Player` on the Qt thread, which bumps `coversReady` so QML asks again. Qt's `Image` decodes the
file (asynchronously) and caches it in memory.

## Details
- `Cover { file, track, stamp }`: the image file if any, the MPD path of a track of the album, and that track's last-modified
  time (so replaced art is noticed).
- The cache key is a hash of the track, the stamp, the size and the image file's path and modification time. It is not
  stable across Rust versions, which only costs a one-time cache miss.
- Thumbnail sizes come in 128 px steps (256 to 1024), chosen by the page from the on-screen size and the zoom.
- `binary` talks to MPD over a raw TCP connection because the `mpd` crate has no `readpicture`. It sets `TCP_NODELAY`, asks
  for 1 MiB chunks (`binarylimit`) and writes each request in one go: without these, each cover took 1 to 4 seconds.
- MPD allows 10 connections by default, hence only 4 workers (plus the backend's).
