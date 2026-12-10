# `src/playbar.rs`

The bar at the bottom: a progress line, three buttons, the song name and the time.

- `show(ui, state, status, song, backend) -> bool`; the result is true when the song name was clicked (the app then toggles
  the focus).
- The **progress line** is FastFrame's `Slider` (thumb only on hover). The slider is taller than its bar, so it is placed in a
  child ui that starts above the playbar's top edge (reserving no room), on a foreground layer: the bar sits exactly on the
  edge and the thumb is not clipped. A seek is sent when the pointer is let go (`Slider::committed`); while dragging, the
  position shown is the dragged one (`State::drag`).
- The **buttons** (previous, play/pause, next) are drawn with shapes (`Icon`, `paint_icon`), because FastFrame's icon set has
  no skip icons.
- The **time** is monospace, so it does not jitter as the digits change.
- Constants: `ROW_H` (row height), `TIME_W` (room kept for the time), `NAME_LIFT` (nudge so the name looks centred).
