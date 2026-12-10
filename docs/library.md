# `src/library.rs`

The album library: one `Album` per folder of the MPD database, how to sort and search them.

## Loading (`load`)
`listall` returns only file paths, so files are grouped by folder and the tags (`lsinfo`) of the **first file of each
folder** name the album: Album (else the folder name), AlbumArtist (else Artist), the year from Date, and the last-modified
time (used for "New"). The cover is the best image in the folder (`find_cover`: `cover`, `folder`, `front` or `album`
first, else any jpg/png), else the first track's embedded art.

Consequence: albums are folders. A multi-disc album in `CD1`/`CD2` folders is two albums; a folder of loose songs is one.

## Sorting (`Sort`)
`Artist` (then year, then title), `Title`, `Year`, `Added` (shown as "New", newest first), `Random` (a hash of a seed, so
the order stays put until it is picked again). `apply(list, reverse, seed)` sorts and then reverses. Each has a letter
(`a`, `t`, `y`, `n`, `r`) for the sort list.

## Searching
`fuzzy(items, query)` returns the indices of the items that match, best first, using `nucleo-matcher` (smart case; several
words are separate patterns). `search(albums, query)` applies it to each album's "artist title year". The queue page uses
`fuzzy` too.

## Helpers
`at(file)` wraps a path in a `Song` (the `mpd` crate only accepts a `Song` as a path argument).
