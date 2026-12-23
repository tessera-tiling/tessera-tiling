# crates/tessera-app/tests/preferences/ui_and_parity

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
UI provider parity and HUD tests: validation parity, HUD placement and thumbnails, tray model, preference rows and the plugin loader. Included by `tests/preferences/ui_and_parity.rs` (target `preferences`), which also pulls GTK support.

## Key Files
| File | Description |
|---|---|
| `debug_report_and_capabilities_parity.rs, native_error_parity.rs, *_validation_parity.rs, mouse_and_general_validation_failures.rs` | Parity and validation tests. The cross-provider parity test is `smoke_xfwm4/cross_provider_ui_parity.rs`. |
| `hud_*.rs, layout_hud_thumbnail.rs` | HUD placement, window count, first frame and thumbnail. |
| `tray_*.rs, preference_rows_dispatch.rs, mouse_preferences_events.rs, reload_language.rs, permission_missing_by_backend.rs, ui_plugin_loader.rs` | Tray, rows, events, language reload, permission state and plugin loader. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
Window-opening tests run only under a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-app --test preferences ui_and_parity::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
