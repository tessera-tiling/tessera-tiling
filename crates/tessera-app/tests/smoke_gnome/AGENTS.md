# crates/tessera-app/tests/smoke_gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Live tests with the shipped GNOME Shell extension and the real `tessera` binary. Included by `tests/smoke_gnome.rs`. Every test is `#[ignore]`d.

## Key Files
| File | Description |
|---|---|
| `gnome_drag_retile_live.rs, gnome_multi_output_live.rs, gnome_size_steps_live.rs` | Drag retile, two monitors, and terminals that resize only in whole cells. |
| `gnome_tessera_live.rs, gnome_tessera_reconnect_live.rs, gnome_shell_death_live.rs` | Tiling real windows, extension disable and enable, and a killed compositor. |
| `gnome_extension_live.rs, gnome_surfaces_live.rs, gnome_preferences_degraded_live.rs` | The extension with the real GNOME tools, its surfaces, and Preferences with the extension removed. |
| `gnome_adwaita_integration.rs, prefs_main_pane_live.rs, gnome_autostart_default_live.rs` | libadwaita preferences window, main-pane count across a restart, and start at login. |
| `gnome_signal_trace_live.rs, wayland_maximized_live.rs` | Resize signal trace, and Maximized reconcile diagnostics (also on KDE Wayland). |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file. A test that prints `UNRUN` did not pass.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --profile tier4 --run-ignored only --test smoke_gnome` inside the matching live session. Never run it on the user's display or session bus.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
