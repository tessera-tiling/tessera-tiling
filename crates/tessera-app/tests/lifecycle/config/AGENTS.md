# crates/tessera-app/tests/lifecycle/config

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Configuration and preferences persistence tests: diagnostics, discovery, language, shortcuts, stacking, rule switches and the monitor/layout scope. Included by `tests/lifecycle/config.rs` (target `lifecycle`).

## Key Files
| File | Description |
|---|---|
| `config_*.rs` | Diagnostic and error localization, discovery regression, saved-unsynced. |
| `preferences_*.rs, prefs_monitor_layout_scope.rs, main_pane_preferences_persistence.rs` | Preferences persistence, language, margins toggle, shortcuts model, stacking, monitor scope. |
| `reset_layouts_reread.rs, rules_cache.rs, rule_enabled_switch.rs, dual_look_edit_and_reject.rs` | Layout reset, rules and look editing. |
| `area_layout_per_monitor.rs, custom_layout_per_monitor.rs, padding_per_monitor.rs, layout_under_pointer.rs` | Layouts and padding with a layout per monitor, and the monitor that a layout command changes. |
| `arrangement_saved.rs, custom_layout_restart.rs, global_layout_sizes.rs, saved_layout_matrix.rs, floating_area_at_start.rs` | What is saved and in force again after a restart, and no frame requests for a Floating area at start. |
| `layout_detail_controls.rs, resize_step.rs, window_limit_shortcut.rs, open_preferences_follow.rs` | Layout card controls, resize step, window limit, and an open Preferences window that follows outside changes. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test lifecycle config::`; window-opening tests (`dual_look_edit_and_reject.rs`, Linux) run only under a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-app --test lifecycle config::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
