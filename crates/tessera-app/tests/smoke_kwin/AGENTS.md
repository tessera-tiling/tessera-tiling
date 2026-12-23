# crates/tessera-app/tests/smoke_kwin

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Live tests with the shipped KWin script and the real `tessera` binary. Included by `tests/smoke_kwin.rs`. Every test is `#[ignore]`d.

## Key Files
| File | Description |
|---|---|
| `kwin_drag_retile_live.rs, kwin_multi_output_live.rs` | Drag retile and two monitors. |
| `kwin_script_absent_live.rs, kwin_tessera_log_live.rs` | The daemon without the KWin script, and the localized daemon log. |
| `kwin_debug_windows.rs, cli_debug_info_kwin_verified.rs` | `tessera debug windows` and `tessera --debug-info`. |
| `platform_integrations.rs` | The KWin script endpoint is served for the registered backend. |
| `prefs_main_pane_live.rs` | Main-pane count in Preferences retiles once and survives a restart. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file. A test that prints `UNRUN` did not pass.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --profile tier4 --run-ignored only --test smoke_kwin` inside the matching live session. Never run it on the user's display or session bus.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
