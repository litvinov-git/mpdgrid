# `src/covers.rs`

Album covers, loaded in the background so scrolling never waits for the disk or the network.

## Pipeline
The window asks through its `cover` callback. `Covers::get(path, size)` returns the image if it is in memory, otherwise
reads the thumbnail from disk right there (so covers never flash in after a search); only a cover with no thumbnail yet is
queued, and shows as an empty square until it is made. Four worker threads (`WORKERS`) take jobs **last-in first-out**, so what just scrolled into view loads
first. A job (`load`) makes
`~/.cache/mpdgrid/covers/<hash>.jpg` from the source: an image file in the album folder (`library::find_cover`), else the track's embedded art via MPD
   `readpicture`, else MPD `albumart`; decoded and downscaled to `size`, then written to the disk cache
   (write to a temporary name, then rename).

A finished worker hands the pixels to the UI thread, which keeps them and bumps `covers-ready` so the window asks again.
The workers decode, so an image already seen appears at once. The memory cache is never emptied.

## Details
- `Cover { file, track, stamp }`: the image file if any, the MPD path of a track of the album, and that track's last-modified
  time (so replaced art is noticed).
- The cache key is a hash of the track, the stamp, the size and the image file's path and modification time. It is not
  stable across Rust versions, which only costs a one-time cache miss.
- Thumbnail sizes come in 128 px steps (256 to 1024), chosen by the page from the on-screen size and the zoom.
- `binary` talks to MPD over a raw TCP connection because the `mpd` crate has no `readpicture`. It sets `TCP_NODELAY`, asks
  for 1 MiB chunks (`binarylimit`) and writes each request in one go: without these, each cover took 1 to 4 seconds.
- MPD allows 10 connections by default, hence only 4 workers (plus the backend's).
