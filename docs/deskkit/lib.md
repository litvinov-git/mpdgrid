# `crates/deskkit/src/lib.rs`

`deskkit`: the pieces the desktop apps share, on top of egui and FastFrame. Modules: `theme` (palette, shape, metrics),
`file` (a theme file with live reload), `input` (keys matched against egui events), `widgets` (key guide, list rows, inline
field). The highlight/focus model and an action/keymap layer are planned (`ROADMAP.md`). The `gallery` crate
(`docs/gallery/overview.md`) shows the widgets on fake data. Apps depend on it as `deskkit.workspace = true`.
