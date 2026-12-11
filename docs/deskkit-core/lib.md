# `crates/deskkit-core/src/lib.rs`

`deskkit-core`: what the desktop's apps share that needs no toolkit. Today only `keys` (a configured key as data). The
core crates depend on it (`mpdgrid-core` re-exports it as `keys`); `deskkit` matches it against egui's events.
