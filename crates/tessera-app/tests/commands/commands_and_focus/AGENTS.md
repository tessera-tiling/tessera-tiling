# crates/tessera-app/tests/commands_and_focus

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Session behavior through the fake backend: command errors, event queue, focus and pointer warp, input replay, shutdown, shortcuts, startup language, wake-up and tick budget, window lifecycle and floating rules. Included by `tests/commands/commands_and_focus.rs` (target `commands`).

## Key Files
| File | Description |
|---|---|
| `command_error_localization.rs, startup_language.rs` | Localized errors and startup language. |
| `event_queue_overflow_and_resnapshot.rs, session_invalidation.rs, new_windows_to_main_observation.rs` | Event queue and observation. |
| `shortcut_*.rs, shortcuts_section_validation_parity.rs` | Shortcut diagnostics, lifecycle, parity and validation. |
| `lifecycle_shutdown_no_inventory.rs, shutdown_refusal_logged_once.rs, shutdown_unsynced_warning.rs, signal_force_exit.rs` | Shutdown paths. |
| `wakeup.rs, wake_step.rs, tick_budget.rs` | Loop wake-up decisions and tick budget. |
| `operation_trace.rs, reconcile_structured_trace.rs` | Operation trace and structured reconcile trace. |
| `open_windows_model.rs, open_fullscreen_rule.rs, os_fullscreen_live.rs, window_lifecycle_and_floating_rules.rs` | Open windows, fullscreen and floating rules. |
| `focus_and_pointer_warp_parity.rs, input_replay.rs, manual_command_while_suspended.rs, script_selection_lifecycle.rs, space_change_hud.rs, startup.rs` | Focus, input replay, suspension, script selection, space change and startup. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (e.g. `... command_error_localization`). Files named `*_live.rs` need their live session.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
