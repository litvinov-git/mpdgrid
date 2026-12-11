# `crates/egui/src/theme.rs`

The look, set once at start: `install(ctx)`.

- **Fonts**: `fastframe_fonts::FontSetup` (the platform's UI font plus installed fallbacks for other scripts), rendered with
  the desktop's hinting and anti-aliasing from `fastframe_text::detect()` (about 1.5 ms).
- **Colours**: a dark palette (`BaseColors`) given to FastFrame, which also feeds egui's own visuals.
- **Shape**: radius 0 (square corners everywhere); FastFrame's inputs type in the body size, like the rest of the text.
- The theme is forced dark.
