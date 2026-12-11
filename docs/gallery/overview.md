# `crates/gallery`

Drafting UI without an app: the `deskkit` widgets on fake data.

```sh
just gallery                                   # the window
just shot "details list" /abs/out.png 1.3 700x260   # one specimen as a PNG, headless (no window, no compositor)
cargo run --release -p gallery -- --list       # the specimens
```

- **`specimens.rs`**: the list of specimens (`ALL`), each a function drawing a widget in states that break layouts (long
  text, many entries, empty values). Add one there and it is in the window and in `--shot`.
- **The window** (`main.rs`): a sidebar of specimens, "three widths" (the specimen at 320, 560 and 900 pt side by side) and
  "tweak theme". It uses `file::install_watched`, so editing `~/.config/desk/theme.toml` restyles it live.
- **`tweak.rs`**: colour pickers and sliders for the palette, radius and metrics, applied as they move; Save writes the
  theme file (which every watching app then picks up), Reset goes back to the desk theme.
- **`shot.rs`**: `egui_kittest` with its wgpu renderer renders a specimen at a given size and pixels-per-point to a PNG (the
  fractional scales are where text sharpness differs). It renders through wgpu, not glow like the apps, so the pixels
  may differ slightly from a real window.
