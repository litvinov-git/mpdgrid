# `crates/deskkit-core/src/keys.rs`

A configured key as plain data, for every toolkit.

- `Bind { key, ctrl, alt, shift }`, parsed from `f`, `ctrl+f`, `alt+shift+enter`. `key` is one lower-case ASCII character or
  one of `NAMED` (`enter`, `escape`, `up`, `f1`...); `esc`, `return`, `arrowup`, `plus`... are spelled out to those.
  `shift` is `None` for a symbol written without Shift (some layouts need it to type it) and otherwise says whether Shift is
  wanted. A capital letter alone means Shift.
- `shifted()` is the same key with Shift (the focus binds); `label()` is how it is shown (`Ctrl + F`).
- Matching a key event is the UI crate's job (egui: `deskkit::input`).
