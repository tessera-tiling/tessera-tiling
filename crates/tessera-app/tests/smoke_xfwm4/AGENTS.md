# crates/tessera-app/tests/smoke_xfwm4

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Tier 4 tests on a private X display with xfwm4: the real adapter, the real `tessera` binary and the real GTK windows.

## Key Files
| File | Description |
|---|---|
| `xfwm4_drag_retile_live.rs, mouse_resize_live.rs` | A dragged window returns to its cell or swaps cells; a pointer resize persists in each layout |
| `os_fullscreen_live.rs, conc_live_repro.rs` | System full screen leaves and returns to the plan; minimum sizes beside a panel with `ignore-menu-bar` |
| `open_windows_x11_live.rs, cli_debug_spawn_live.rs, cli_debug_info_no_wm.rs` | The window picker list without a session bus; debug subcommands with and without a window manager |
| `accent_swatch_click.rs, preferences_margins_toggle_widget.rs, prefs_main_pane_live.rs, prefs_monitor_layout_scope_live.rs` | A change made in the preferences reaches the configuration file or the real windows |
| `preferences_stacking_live.rs, hud_remap_smoke.rs` | Stacking of the Preferences window and the HUD; the HUD survives a second map |
| `cross_provider_ui_parity.rs, dual_look_edit_and_reject_live.rs` | The GTK and libadwaita looks reach the same model state, also on a refused edit |
| `rules_retry_real_config.rs, ui_plugin_loader_live.rs` | Retry saves a kept rule once; the GTK UI plugin loads and a mismatched build is refused |

## For AI Agents

### Working In This Directory
These files are modules of the `smoke_xfwm4*` targets in `../`; see the target table in `../AGENTS.md`. Never run them on the user's display.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --profile tier4 --run-ignored only --test <target>` inside the `x11` live session (`x11-dummy` for the two-monitor test, `x11-bare` for the test with no window manager, `all` for `preferences_margins_toggle_widget.rs` and `rules_retry_real_config.rs`).

## Dependencies

### Internal
`tessera_app`, `tessera_app_test_support` (imported as `common`), `tessera_backend_x11`, `tessera_ui_gtk`, `tessera_ui_adwaita`, `tessera_ui_linux_test_support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
