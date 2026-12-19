# crates/tessera-ui-gtk-toolkit/tests/reload_scenarios

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
What `tessera service reload` does to the Preferences window of a GTK-family provider. Not a test target of its own: other test targets include `mod.rs` through `#[path]`, passing the look as a parameter (the GTK tests with the plain look and libadwaita's when it loads, the libadwaita crate's test with libadwaita's); the including test provides `support`.

## Key Files
| File | Description |
|---|---|
| ``mod.rs`` | The scenarios, parameterized by look. |

## For AI Agents

### Working In This Directory
- Keep it free of a `main.rs`; the including target supplies `support`.

### Testing Requirements
Test target: `tests/reload_scenarios/main.rs` (it `mod`s every file here).
- Not a test target of its own: included through `#[path]` by `tests/preferences_window/reload.rs` and by `crates/tessera-ui-adwaita/tests/preferences/reload/window.rs`. Run both: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_window` and `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences`.

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
