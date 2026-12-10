# `src/details.rs`

What the options pane lists about an item. `item(path, albums, queue)` returns an `Item { title, subtitle, rows }`.

- Album: artist, the album-wide tags of its first song, number of songs, length, added, **Path**.
- Song: every tag (title and artist are the heading), length, modified, place in the queue, **Path**.
- `rows` tidies tags: nicer names (`label`), no `00:00:00` on dates, several values of one tag joined. Empty rows are dropped.

Also `fmt_time` (`3:07`) and `title` (the title tag, else the file name), used by the queue too.
