# crates/tessera-ui-gtk-toolkit/tests/parity

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
UI parity inventory: the window built from the neutral model shows every section, every searchable control, one working command per section and a visible, localized rejection, in every compiled look and shipped locale.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``controls.rs`, `controls_table.rs`, `table_checks.rs`` | Controls inventory against the neutral tables. |
| ``dispatch.rs`, `edits.rs`` | Command dispatch and edits. |
| ``kinds.rs`` | Node kinds. |
| ``session.rs`` | Session fixture. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/parity/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test parity --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
