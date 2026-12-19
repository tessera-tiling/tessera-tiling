# crates/tessera-ui-gtk-toolkit/tests/periodic_scheduling

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The periodic scheduling test, alone in its binary: with the wake trigger or the tray clipboard test in one process it hangs.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``periodic_scheduling.rs`` | The test. |

## For AI Agents

### Working In This Directory
- Keep this a single-test binary; do not merge it with `wake_trigger` or `tray_clipboard`.

### Testing Requirements
Test target: `tests/periodic_scheduling/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test periodic_scheduling`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
