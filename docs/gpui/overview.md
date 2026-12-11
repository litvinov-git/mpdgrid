# `crates/gpui`: mpdgrid with GPUI

The GPUI version (binary `mpdgrid-gpui`), built on the same `mpdgrid-core` as the egui one. It uses
[`gpui-component`](https://crates.io/crates/gpui-component) for what it has ready, and GPUI's own model for the rest. On the
`gpui` branch only; `main` stays egui.

## GPUI's model, and where this crate uses it
| GPUI idea | Used for |
| --- | --- |
| `Entity<T>` + `Render` | `App` is the one view (`app.rs`); `Root` (gpui-component) wraps it. Nothing else holds state except a few input and slider entities. |
| `cx.notify()` | A frame is only drawn after a notify. The backend's and the covers' `wake` send on an `async_channel`; one task notifies `App` (`App::new`). An idle player draws nothing. |
| **Actions + key contexts** | Every key is an action (`keys.rs`): `Search`, `Sort`, `Move { way, focus }`, `Pick { letter }`... bound from the config's `[keys]` with `KeyBinding::load`, in the `Mpdgrid` context. `!Input` keeps letters typing in a text field; the `Choosing` context (set while a sort list or an options step is open) binds `a`..`z`, `0`..`9` to `Pick`. No hand-written key matching. |
| `uniform_list` | The album grid (one row per list item, cells inside) and the queue; only visible rows are built. Scroll to the highlight with `UniformListScrollHandle`. |
| `img(Arc<RenderImage>)` | Covers. `covers.rs` wraps the core `Loader`'s pictures (swapping to BGRA). |
| `cx.listener`, `on_mouse_move`, `on_click` | The pointer: moving over an item highlights it, a click plays it. |
| gpui-component `Input`, `Slider`, `Button`, `Icon` | The search and playlist-name fields, the progress line, the playbar's buttons. |
| gpui-component theme | Dark theme from `Theme::change`; no custom drawing for colours except through `cx.theme()`. |

## Files
`main.rs` (start-up, bindings, window), `app.rs` (state, key handlers, the frame), `grid.rs` (albums), `now_playing.rs` (queue
and the cover page layout), `panes.rs` (options and keybinds panes), `guide.rs` (the key guide), `playbar.rs`, `page.rs`
(highlight, search field, sort of one page), `keys.rs`, `covers.rs`.

## Not done yet / differences from `UI.md`
- Looks: gpui-component's default dark theme, not `UI.md`'s colours; rounded corners of its controls are not removed; the
  fonts are GPUI's defaults, not the desktop's.
- Zoom (Ctrl +/-) and `now_playing_scale` are not implemented.
- Now playing is always cover-on-top (no side-by-side cover in a tall window), and the panel sizes are approximations of §3.
- Space typed into the search field and the keys on non-US layouts have not been tried (GPUI reports keys its own way).
- Not verified by eye: the session this was written in had no way to open or capture the window. It builds, starts, and
  stays running; behaviour is covered by what could be checked headless (see the tests).
