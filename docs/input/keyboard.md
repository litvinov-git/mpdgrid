# `src/input/keyboard.rs`

Keys and keybinds on any keyboard layout. Binds are matched against egui's **key events**, never against the typed text (which
is in the layout's own alphabet). egui-winit names a key by the layout's character when egui knows it, and by its
position on the US layout otherwise: Dvorak and AZERTY keep their letters, Russian or Greek use the positions.

- `Bind`: a configured key with its modifiers, parsed from `f`, `ctrl+f`, `alt+shift+enter`. `pressed(event)` wants
  exactly those modifiers; for a symbol or digit written without Shift, Shift is ignored (some layouts need it). A capital
  letter alone means Shift. `?` also matches Shift and the `/` position, because the Russian layout types a comma there.
  `shifted()` is the same key with Shift (the focus binds); `label()` is how it is shown (`Ctrl + F`).
- `plain(event, key)`: a fixed key (arrows, Enter, Esc) with no modifier.
- `typed(event)`: the Latin letter or digit pressed, for the sort list and the options.
- Space plays or pauses only if the press also **typed** a space (`input.rs`): a layout switch types nothing. That covers
  Super+Space, whose Super egui does not report.
- Super cannot be used in a bind, and Super+letter, if the compositor lets it through, looks like the letter.

Tests: parsing, exact modifiers, layouts, `?`, `typed`.

Text fields (search, playlist name) read the typed text as usual, so **no bind acts while one has the keyboard**.
