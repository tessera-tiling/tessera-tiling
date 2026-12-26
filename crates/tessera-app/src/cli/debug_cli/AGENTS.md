# crates/tessera-app/src/cli/debug_cli

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Headless diagnostics: `tessera debug windows`, `tessera debug apps` and `tessera --debug-info`. Nothing here initializes GTK; the window system is read through the backend-neutral inspection facet.

## Key Files
| File | Description |
|---|---|
| `../debug_cli.rs` | Report types (`DebugInfoReport`, `ConfigStatus`, `InspectionRead`, `InspectionFailure`, `UiPluginDebugInfo`) and `UiRefusal`. |
| `collect.rs` | Reads the configuration the controller would load and the window system (`collect_debug_info`, `ui_status`), and the conciliator's view the running daemon answers over the control socket (`read_conciliator`). |
| `render.rs` | Pure functions rendering the dumps as aligned text or JSON (`render_windows`, `render_apps`, `append_conciliator`). |
| `render/debug_info.rs` | The `--debug-info` report as text lines and JSON (`render_debug_info`). |

## For AI Agents

### Working In This Directory
- Keep `render.rs` pure so it stays unit-testable without a display.
- Only collection (`collect.rs`) touches the backend; reads go through `tessera-backend` facets.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli cli_debug::`; `cargo nextest run --locked -p tessera-app --test cli cli::` (`debug_cli_orders`, `cli_debug_info_*`).

## Dependencies

### Internal
`tessera_backend`, `tessera_config`, `tessera_control`, `tessera_core`, `tessera_i18n`, `tessera_ui`, `crate::platform`, `crate::error`.

### External
`serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
