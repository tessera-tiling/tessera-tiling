# crates/tessera-ui-gtk-toolkit/tests/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The GTK HUD: its text, window size and placement, focus, and the first frame it paints.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``a11y_hud_label_truncation.rs`` | Label truncation. |
| ``actions.rs`, `child.rs`` | HUD action and child helpers/tests. |
| ``hud_above.rs`` | Stacking above windows. |
| ``hud_card_capture.rs`, `hud_card_gnome.rs`, `hud_card_wm_shadow.rs`` | Card rendering under different window managers. |
| ``hud_device_pixels.rs`` | Device pixel handling. |
| ``hud_first_frame.rs`` | First painted frame. |
| ``hud_focus.rs`` | Focus avoidance. |
| ``hud_native_window_size.rs`, `hud_text_room.rs`, `hud_workarea.rs`` | Size, text room and work area. |
| ``hud_smoke.rs`` | Smoke test. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/hud/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test hud --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
