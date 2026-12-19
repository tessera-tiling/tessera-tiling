# crates/tessera-ui-gtk-toolkit/tests/preferences_settings

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Measures of rows on the settings pages, including Greybird (XFCE) theme roles.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``greybird_theme_roles.rs`` | Theme role colours. |
| ``idioma_row.rs`` | The language row. |
| ``xfce_controls.rs`, `xfce_value_field.rs`` | XFCE control and value field measures. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/preferences_settings/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_settings --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
