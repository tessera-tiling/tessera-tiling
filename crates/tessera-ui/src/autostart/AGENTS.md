# crates/tessera-ui/src/autostart

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The login-autostart contract every platform provider implements, plus the neutral policy for desktops that start sessions from desktop entries and user units.

## Key Files
| File | Description |
|---|---|
| `../autostart.rs` | `AutostartProvider`, `AutostartState`, `AutostartError`, `AUTOSTART_ARG`, the unsupported provider |
| `plan.rs` | Pure `plan_autostart`, `effective_state`, `is_controller_command`: who owns a command line and which edit the entry gets |
| `service.rs` | `DesktopServiceManager` contract and `ServiceUnit*` types for user-session service managers |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Adapters read and write the files and run units; this directory only decides and returns a `Plan`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^autostart_plan::/))'`; also `cargo nextest run --locked -p tessera-ui --all-features`.

## Dependencies

### Internal
Used by `tessera-ui-platform-freedesktop`, `tessera-ui-macos`/`-platform-macos` and the Windows provider crates through the trait.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
