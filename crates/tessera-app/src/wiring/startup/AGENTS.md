# crates/tessera-app/src/wiring/startup

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Parts of controller startup: what the controller hands the UI, and the first-run autostart rule.

## Key Files
| File | Description |
|---|---|
| `ui_bridge.rs` | Reload, the preferences callback and the command actions (`reload_configuration`, `preferences_on_change`, `ui_provider_messages`). |
| `first_start.rs` | Recognize an unanswered first launch without changing login settings. |
| `preferences_window.rs` | The preferences-only process (`--preferences-window`): a client of the running controller that opens no backend session and ends with the window or the controller. |
| `steps.rs` | The startup steps: environment, session load, application claim, preferences and first pass. |
| `tests.rs` | Unit tests. The public steps `claim_application`, `configure_preferences` and `install_reopen_action` are checked in `tests/preferences/startup_claim_application.rs`. |

## For AI Agents

### Working In This Directory
Startup must not install compositor integrations or request persistent permissions without explicit user consent.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::startup`; `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`startup`, `startup_language`).

## Dependencies

### Internal
`tessera_config`, `tessera_core`, `tessera_i18n`, `tessera_settings`, `tessera_ui`, `super`, `crate::platform`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
