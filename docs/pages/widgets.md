# `src/pages/widgets.rs`

The pieces that look and behave alike wherever they appear. Use these rather than laying out another one.

- `guide(ui, entries) -> Option<usize>`: a key guide on a centred line, `[A] Artist [T] Title ...`, with no heading
  (`Entry = (key, name, current)`; the current choice is underlined). Names are the size of the search field's text
  (`GUIDE_TEXT`). A keycap stays with its name; when one line is not enough, the entries are shared evenly
  between as few lines as they fit on, as a centred grid whose keycaps line up. Returns the clicked entry. Used by the sort list and
  the options' actions.
- `entry(key, name, current)`: an entry with its name capitalized.
- `rows(len, size)`, `row(ui, size, lead, text, trail_w, background)`, `soft(ui)`: the one row every list is made of: a
  muted lead column, the text, and room at the right. The queue, the details and the keybinds all use it.
- `list(ui, pairs, size, keycaps)`: pairs as rows: a name and its value or, with `keycaps`, the action and its keycap at
  the right. Used by the options pane's details and the keybinds pane.
- `field(ui, input, id, focus)`: a boxless text field that takes the keyboard once. Used by search and the new playlist.
- `capitalized(label)`: a capital first letter.
