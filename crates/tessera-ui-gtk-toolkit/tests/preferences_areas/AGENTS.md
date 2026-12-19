# crates/tessera-ui-gtk-toolkit/tests/preferences_areas

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Areas and windows page: layouts, previews, monitors and areas.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``fixture.rs`` | Page fixture. |
| ``cards.rs`, `rows.rs`, `segments.rs`, `selection_bar.rs`` | Cards, rows, segments, selection bar. |
| ``drag.rs`, `moves.rs`, `keyboard_flow.rs`` | Drag, moves and keyboard flow. |
| ``layout_preview_geometry.rs`` | Preview geometry. |
| ``obey_align_area.rs`` | Alignment obeys the core. |
| ``preferences_areas_monitors.rs`` | Monitor tabs. |
| ``window_list_ink.rs`` | Window list drawing. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/preferences_areas/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_areas --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
