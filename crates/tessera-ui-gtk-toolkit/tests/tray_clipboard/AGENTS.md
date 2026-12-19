# crates/tessera-ui-gtk-toolkit/tests/tray_clipboard

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The tray clipboard test, alone in its binary: with the periodic scheduling test in one process the copy callback never arrives.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``tray_clipboard.rs`` | The test. |

## For AI Agents

### Working In This Directory
- Keep this a single-test binary.

### Testing Requirements
Test target: `tests/tray_clipboard/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test tray_clipboard`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
