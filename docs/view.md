# `src/view.rs`

Small types for the layout and the keys:

- `View`: `Split` (Now playing and the albums together; which side is which is `layout.md`) or `Single` (one page). Saved in the state.
- `Focus`: `Albums` or `NowPlaying`, the page the keys act on (and the page shown in the single view).
- `Nav`: a move (`Up`, `Down`, `Left`, `Right`) or `Enter`, from the arrows and the configured letters.
- `toggled()` on `View` and `Focus`. Test: they flip back.
