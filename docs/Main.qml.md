# `src/Main.qml`

The whole UI, in stock Qt Quick Controls (Fusion style with a dark palette), compiled into the binary.

## Layout
`stage_` (an `Item` scaled by `zoom`) holds a `GridLayout` with Now playing and the albums (side by side when wide, stacked
when tall), then the playbar (`Slider`, three `ToolButton`s, name, time). The options pane replaces Now playing. In the
single view only the focused page is visible. `Popup` for the keybinds.

- `CoverPage`: a cover with a column beside or under it, shared by Now playing and the options. `Heading`, `Tile` (keycap
  and name, for the sort lists and options).
- Albums: `GridView` whose model is `backend.grid(...)`. Songs: `ListView` of `ItemDelegate`. Highlight and scrolling
  to it come from the views' `currentIndex`.

## State and keys
`single`, `focusPage`, `active` (is the focus shown), `options` + `stage`, `modes` (search/sort per page), the album sort.
All keys go through `handleKey` (the window's item and the text fields both call it); `optionsKey` handles them while the
options are open. The focus follows the pointer (`follow`, only when it really moves). Ctrl +/- are `Shortcut`s. Buttons never take keyboard focus (`Qt.NoFocus`), so Space stays play/pause.
`refocus()` gives the keyboard back to the right place after any change.

## Gotchas
- Grid covers load synchronously: Qt keeps few unused images, so an asynchronous reload after a search flashed blank.
- A binding that calls a slot has no dependency of its own: name the property it should follow first, as in
  `(win.queue, win.backend.matches(...))`.
- `albums` and `queue` are copied into root properties so reading one item does not convert the whole list.
- Logs may go to the journal; run with `QT_FORCE_STDERR_LOGGING=1` to see QML warnings.
