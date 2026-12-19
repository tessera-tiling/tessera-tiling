# crates/tessera-ui-gtk-toolkit/tests/traits04

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The GTK provider shows what the core declares for two parts of the window: one monitor topology with one tab per monitor, and the Layouts behavior groups open without a `Fold`.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | The tests. |

## For AI Agents

### Working In This Directory
- Single-file target.

### Testing Requirements
Test target: `tests/traits04/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test traits04 --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
