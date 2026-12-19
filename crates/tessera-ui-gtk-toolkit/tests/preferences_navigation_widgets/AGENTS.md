# crates/tessera-ui-gtk-toolkit/tests/preferences_navigation_widgets

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Widget-level checks of the navigation shell (Linux only).

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``linux.rs`` | The checks. |

## For AI Agents

### Working In This Directory
- Add widget checks to `linux.rs`.

### Testing Requirements
Test target: `tests/preferences_navigation_widgets/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_navigation_widgets`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
