# crates/tessera-ui-gtk-toolkit/tests/preferences_rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Rules page and its editor sheet, the draft kept across tab switches, and number entries.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``layout.rs`, `window.rs`` | Page layout and window behaviour. |
| ``number_entry.rs`` | Number entries. |
| ``preferences_capture_picker.rs`` | Window capture picker. |
| ``tab_draft.rs`` | Draft kept across tabs. |
| ``editor_surface.rs`` | The XFCE rule editor paints an opaque surface its title reads on. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/preferences_rules/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_rules --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
