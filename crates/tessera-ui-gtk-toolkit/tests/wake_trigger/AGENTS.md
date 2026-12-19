# crates/tessera-ui-gtk-toolkit/tests/wake_trigger

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The wake trigger test, alone in its binary: it drains the default GLib main context and counts what it dispatches, so it cannot share a process with a test that attaches a source to that context.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``wake_trigger.rs`` | The test. |

## For AI Agents

### Working In This Directory
- Keep this a single-test binary.

### Testing Requirements
Test target: `tests/wake_trigger/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test wake_trigger`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
