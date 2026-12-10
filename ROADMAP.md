# Roadmap

Where mpdgrid is going, nearest first. Boxes are unchecked until the work is done. `CLAUDE.md` says how the code works today;
`docs/` has one page per source file.

## Now: fonts, small cosmetic issues, and playerctl

### Fonts and cosmetics
The look is mostly settled; what is left is making it consistent and fixing small things.
- [ ] **One type scale.** Text sizes are set by hand in several places (`text_size`/`heading` in `pages/mod.rs`, the song rows at
  `LIST_TEXT`, the playbar's 1.2x name, the albums' labels, the details list). Pick a small set of roles (FastFrame's `TextRole`
  and `TypeScale` exist) and use them everywhere, so a size change is one edit.
- [ ] **Font rendering check.** The fonts follow the desktop (`fastframe-fonts` + `fastframe-text`); look at sharpness and
  weight on the 1.0, 1.3 and fractional scales, and at the monospace durations (which monospace font egui falls back to).
- [ ] **Keycap contrast.** The letters use the theme's muted colour, which cannot be set per keycap. Either raise that colour for
  the whole theme (placeholders and secondary text get brighter too) or draw the keycaps ourselves.
- [ ] **Playbar buttons.** Prev/play/next are hand-drawn filled shapes because FastFrame has no skip icons; the rest of the app is
  outlined Lucide. Add two skip icons (an `icons!` set) or redraw them to match.
- [ ] **Slider thumb.** The hover thumb on the progress line overlaps the pages; check it looks right at every zoom, and that
  a drag near the top edge still seeks.
- [ ] **Options pane.** The details list's name column is a fixed width; very long names or values are cut with "...". Decide
  whether to wrap or show a tooltip. Check the pane in the single view with no song playing.
- [ ] **Spacing pass.** Gaps between the heading, the options and the list; the empty state of a search with no matches; the
  placeholder of a cover that failed to load (a skeleton was ruled out).
- [ ] **README.** It still says "~100 ms" (it is about 120 ms) and the repo has grown; re-measure and keep the claims true.

### playerctl / MPRIS
Today nothing exposes MPD to the desktop: `playerctl -l` finds no player, so media keys, the panel widget and lock screen do not
work. MPD itself is not an MPRIS player.
- [ ] **Decide how.** Two options:
  1. *Document an external bridge* (`mpDris2` or `mpd-mpris`) and do nothing in the app. Cheapest, works when mpdgrid is closed,
     but one more daemon to run.
  2. *Built in*, with `fastframe-now-playing` (already in the FastFrame workspace; MPRIS on Linux). `NowPlaying::start` runs on its
     own thread; each frame we send it a `State` (playback, position, `Track` with title/artist/album/duration and `art_file`)
     and read back `Command`s (play/pause, next, previous, seek, volume, raise). Our cover thumbnails already live on disk
     (`covers.rs`), which is what `art_file` wants. The player only exists while mpdgrid is running, and it would clash with a
     bridge if both run.
- [ ] **Spike the built-in one**: map `Backend::shared.status` to `State`, map `Command` to `Cmd`, test with `playerctl status`,
  `playerctl metadata`, `playerctl play-pause` and the keyboard's media keys. Decide from how it behaves.
- [ ] Make it a config option (`mpris = true`) so it can be turned off.

## Next: playlists

Stored playlists are only reachable through the options (add to / new) today. The goal is to make them a normal part of the app.
- [ ] **A playlists page**: the stored playlists as a grid (a collage of the first covers, name, number of songs), searched and
  sorted like the albums. Enter loads one into the queue and plays it; options on a playlist.
- [ ] **A playlist's contents** as a list like the queue: play from a song, remove a song, reorder, rename and delete the
  playlist (`pl_delete`, `pl_shift`, `pl_rename`, `pl_remove` exist in the `mpd` crate).
- [ ] **Save the queue** as a playlist (`save`), and append a playlist to the queue without replacing it.
- [ ] **Options on a playlist's songs** (`;`): remove from this playlist, add to another.
- [ ] Fix the current limits: only 9 playlists are reachable in "add to" (add paging or a search field); a name MPD refuses is
  ignored silently (show the error); a name that already exists appends instead of warning.
- [ ] **Focus/view for a third page.** The model is two pages (Albums, Now playing); decide whether playlists are a mode of the
  albums pane (a switch, like the sort) or a third page, and how Tab reaches it.
- [ ] **Library freshness.** The library is read once per connection. Use MPD's `idle` (database, stored_playlist) to refresh live,
  so new music and new playlists appear without a restart.
- [ ] Multi-disc albums (one folder per disc) show as several albums; group by album tag, or by the parent folder.

## Later: more than one backend

mpdgrid is a client of MPD only. The aim is to talk to other sources through the same interface, so the UI does not care.
- [ ] **Separate the player from the UI.** `mpd::Song`, `mpd::Status` and `Cmd` leak into `pages/` and `app.rs`; `library.rs` and
  `covers.rs` speak MPD directly. Define the app's own types (a track, an album, the queue, the status, the commands) and move all
  MPD code behind them (`backends/mpd.rs`).
- [ ] **A backend trait** with capabilities, because backends differ: can the queue be reordered, are there stored playlists,
  does it have a library at all, where do covers come from, can it seek.
- [ ] **A `backend` setting** in the config (`"mpd"` first) and the connection details per backend.
- [ ] **A second backend** to prove the interface. Candidates, roughly by effort:
  - *MPRIS players* (control whatever plays, read its metadata): no library or grid, only Now playing and the playbar.
  - *Subsonic-compatible servers* (Navidrome, Airsonic, Gonic) over HTTP: albums, covers and playlists come from the server.
  - *Jellyfin*: similar, a different API.
  - *Local files* (decode and play ourselves, e.g. symphonia + an audio output): turns mpdgrid into a player; the largest step.
- [ ] Only then: a build for Android was mentioned in the README (egui can run there; the MPD client part would work over the
  network).

## Ideas, not scheduled
- The album grid filling the window with whole rows (no half row at the bottom).
- A custom icon for the desktop file.
- Lower memory: one malloc arena (about 7 MB), and `__EGL_VENDOR_LIBRARY_FILENAMES` to skip the unused NVIDIA driver (about 15 MB).
- Startup: the first window takes about 120 ms with a warm cover cache; `fastframe_text::detect()` is 1.5 ms of that.
