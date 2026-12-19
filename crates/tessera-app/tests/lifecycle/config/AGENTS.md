# crates/tessera-app/tests/config

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Configuration and preferences persistence tests: diagnostics, discovery, atomic writes, extends, language, shortcuts, stacking, rule switches and the monitor/layout scope. Included by `tests/lifecycle/config.rs` (target `lifecycle`), which also pulls GTK test support.

## Key Files
| File | Description |
|---|---|
| `config_*.rs` | Diagnostic and error localization, discovery regression, saved-unsynced, write atomicity. |
| `preferences_*.rs, prefs_monitor_layout_scope*.rs, main_pane_preferences_persistence.rs` | Preferences persistence, language, margins toggle, shortcuts model, stacking, monitor scope. |
| `extends_integration.rs, reset_layouts_reread.rs, rules_cache.rs, rules_retry_real_config.rs, rule_enabled_switch.rs, dual_look_edit_and_reject.rs, accent_swatch_click.rs` | Config extends, layout reset, rules and look editing. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test lifecycle config::`; GTK-driven modules: Window-opening tests run only under a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-app --test lifecycle config::`. Files ending `_live.rs` need a live session.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
