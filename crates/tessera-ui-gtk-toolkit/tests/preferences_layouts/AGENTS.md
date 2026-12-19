# crates/tessera-ui-gtk-toolkit/tests/preferences_layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The main-area group of the Layouts page: its label stays on one line and the step rows take the core knob gap, not a provider padding. Checks the heading box and the knob-row spacing at three layers.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | The tests. |

## For AI Agents

### Working In This Directory
- Spacing must come from the core knob gap; fail a check that finds provider padding.

### Testing Requirements
Test target: `tests/preferences_layouts/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_layouts --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
