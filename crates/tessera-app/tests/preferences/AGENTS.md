# crates/tessera-app/tests/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The preferences model, its changes and the UI wiring of the session. Target `preferences`; `main.rs` declares the modules.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `preferences_flow.rs, ui_and_parity.rs` | Module files for the directories of the same name. |
| `every_control.rs` | Walks every control of every Preferences page; a control with no effect fails. |
| `fake_application.rs` | Fake UI application that records what the startup steps ask of it. |
| `platform_ui.rs` | The UI registry holds only the providers that the plugins of the build provide. |
| `platform_ui_selection.rs` | Choice of the UI provider from `TESSERA_UI` and the configured style, and its language. |
| `preferences_appearance.rs` | Theme and accent choices are saved and survive a reload. |
| `preferences_model_about.rs` | About facts and session environment in the preferences model. |
| `preferences_model_collision.rs` | Shortcut collisions in the preferences model. |
| `startup_claim_application.rs` | Claim of the application id at startup and its failures. |
| `wiring_language.rs` | A language switch relocalizes the tray and is saved. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `every_control/` | `desk.yml`, the configuration file that `every_control.rs` uses. |
| `preferences_flow/` | See `preferences_flow/AGENTS.md`. |
| `ui_and_parity/` | See `ui_and_parity/AGENTS.md`. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test preferences`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
