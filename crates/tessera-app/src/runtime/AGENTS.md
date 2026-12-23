# crates/tessera-app/src/runtime

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Daemon lifecycle and loop: service-manager notifications, signal intents, the controller tick, HUD and diagnostic reporting, and the panic hook.

## Key Files
| File | Description |
|---|---|
| `daemon.rs` | `DaemonNotifier`, `Notification`, `SignalIntent`, `ReadinessEvent`, `ReadinessState`. |
| `poller.rs` | Controller ticks on the GTK main loop: `PollContext`, `install`, `apply_reload`, `stop_controller`, `stop_after_backend_failure`. |
| `poller/tick.rs` | `TickState`: what one tick drains, applies and reports. |
| `wakeup.rs` | When the controller loop runs: descriptor, nearest deadline or heartbeat, and input queued from another thread. |
| `hud_controller.rs` | HUD and diagnostic reporting: `show_feedback`, `announce`, `report`, `report_diagnostic`, `render_shortcut_collision`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `poller/` | One poll tick and the reload tests of the poller (see `poller/AGENTS.md`) |
| `wakeup/` | When the loop runs: wake machine and runtime handles (see `wakeup/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Charter known deviations: backend-failure streak and limit in `poller.rs`, HUD and shortcut-collision text in `hud_controller.rs`; add no new policy there.
- Signals and service-manager calls come from `crate::platform`; do not add platform `cfg` here.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`signal_force_exit`, `tick_budget`, `wakeup`, `shutdown_*`); `cargo nextest run --locked -p tessera-app --lib runtime`.

## Dependencies

### Internal
`tessera_ui`, `tessera_core`, `tessera_i18n`, `tessera_settings`, `tessera_config`, `tessera_backend`, `crate::wiring`, `crate::platform`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
