# crates/tessera-ui-gtk-toolkit/tests/preferences_mouse

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Mouse page, realized from the core's tree.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | The tests. |

## For AI Agents

### Working In This Directory
- Single-file target.

### Testing Requirements
Test target: `tests/preferences_mouse/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_mouse --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
