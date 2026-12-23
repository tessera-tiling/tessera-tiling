# crates/tessera-app/tests/windows_and_platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Platform-seam tests: backend selection, relaunch, service and autostart, the GUI executable, Windows look row and WinUI runtime staging. Included by `tests/windows_and_platform.rs` together with `service_manager_fake`.

## Key Files
| File | Description |
|---|---|
| `platform_*.rs` | Backend selection, relaunch, service seam. |
| `service_*.rs, autostart_integration.rs` | Service status, JSON, autostart and error mapping. |
| `gui_exe.rs, win_look_row.rs, windows_and_layouts_validation_parity.rs, winui_runtime_stage.rs, xdg_config_path.rs` | GUI executable, Windows rows and validation, runtime staging, XDG configuration path. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test windows_and_platform`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support` (imported as `common`), `tessera_ui_linux_test_support` (`FakeServiceManager`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
