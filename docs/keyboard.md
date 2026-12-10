# `src/keyboard.rs`

Keybinds on any keyboard layout. Binds are matched against egui's **key events**, never against the typed text (which
is in the layout's own alphabet). egui-winit names a key by the layout's character when egui knows it, and by its
position on the US layout otherwise: Dvorak and AZERTY keep their letters, Russian or Greek use the positions.

- `key(bind)`: the egui key of a configured character; `config.rs` rejects a character that has none.
- `bound(event, bind)`: whether the event presses it. A letter's case is its Shift. `?` also matches Shift and the `/`
  position, because the Russian layout types a comma there.
- `typed(event)`: the Latin letter or digit pressed, for the sort list and the options.
- Presses with Ctrl or Alt never match.

Text fields (search, playlist name) read the typed text as usual, so **no character is a bind while one has the
keyboard**; there Tab asks for the options (`app.md`).
