# Roadmap

Where mpdgrid is going, nearest first. Boxes are unchecked until the work is done. `CLAUDE.md` says how the code works today;
`docs/` has one page per source file.

## Now: fonts and small cosmetic issues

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
- [x] Built in, with `fastframe-now-playing` (`docs/mpris.md`). Works while mpdgrid is running; for controls while it is
  closed an external bridge (`mpd-mpris`) would be needed, and would clash with this one.
- [ ] A config option (`mpris = false`) to turn it off.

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
- [x] **Separate the player from the UI.** The app has its own types (`player.rs`) and MPD is behind a `Source`
  (`backend/mpd.rs`).
- [ ] **Capabilities** on `Source`, because backends differ: can the queue be reordered, are there stored playlists,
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
