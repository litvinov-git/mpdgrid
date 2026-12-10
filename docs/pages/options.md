# `src/pages/options.rs`

The options of an item (add to a stored playlist, queue it, start a new playlist) and the pane that shows them.

## The options
- `Target`: `Album(folder)` or `Song(file)`; `files(albums)` gives the files it stands for.
- `Action`: `Queue`, `AddTo(name)`, `New(name)`; `run(target, albums, backend)` sends the matching `Cmd`.
- `Options { target, stage, name, focus }`: a small state machine. Stages: `Menu` (A add to, Q queue, N new), `Playlists`
  (1 to 9 pick a stored playlist), `Name` (a text field; Enter creates). `handle(event, close_key, playlists)` returns a
  `Step` (`Stay`, `Close` or `Do(action)`); Esc and the options key step back or close. `swallows_keys()` is true while no
  text field is open (the app then hides the typed keys from other widgets).
- `buttons(ui, rect, options, playlists)`: draws the current stage as tiles (packed and centred) and returns what a click chose.

## The pane (`show`)
Replaces Now playing (or, in the single view, the whole window). It shows the cover (a wide pane: cover left; a tall one:
cover on top) and, in a column, the title and subtitle, a FastFrame `DescriptionList` of details, and the options.
- Album: year, number of songs, the date it was added, the folder.
- Song: album, track (and disc), year, genre, length, file.

## Which item
A page answers the request (`Prompt::answer_options`): its highlighted item when it has the keyboard, else the one that is
playing. The app then opens the pane with `Options::new(target)`.
