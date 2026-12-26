# crates/tessera-ui/src/application

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The toolkit-neutral application boundary: one trait per duty that a UI provider's runtime implements, and `ApplicationHandle`, the value the composition root holds.

## Key Files
| File | Description |
|---|---|
| `../application.rs` | `ApplicationHandle` and the module list |
| `actions.rs` | `ActionBus` and `ActionRegistry`: named actions the composition root registers and the shell triggers |
| `catalog.rs` | `ApplicationCatalog` contract for app icons, `RgbaIcon`, `UnsupportedApplicationCatalog` |
| `clipboard.rs` | `Clipboard` trait with open-retry constants |
| `lifecycle.rs` | `AppLifecycle`, `UiRuntimeError`, `UiRuntimeFailure`, `SingleInstanceGuard`, `SingleInstanceError` |
| `surfaces.rs` | `HudHost`, `PreferencesHost`, `TrayHost`, `OpenRequest`, `OpenTarget`, `OpenError` |
| `timers.rs` | `Timers`, `WakeRegistration`, `WakeTrigger` |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- A new duty is a trait here with an unsupported or in-memory answer; the OS or toolkit implementation lives in a provider crate.
- Error enums use `thiserror`; `Display` is the message id and its data.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --all-features`; contract coverage in `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^traits_contract::/)) or (binary(=ui_d) and test(/^surface_hosts::/))'`.

## Dependencies

### Internal
`crate::toolkit`, `crate::preferences`, `crate::provider`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
