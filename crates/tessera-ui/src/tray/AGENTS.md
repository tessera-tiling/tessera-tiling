# crates/tessera-ui/src/tray

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The status menu model: protocol-neutral actions and entries, the native-tray backend contract, the planned rows a native menu realizes, shortcut hints, the shell-extension indicator port and the in-memory and unsupported backends.

## Key Files
| File | Description |
|---|---|
| `../tray.rs` | `TrayProvider`, `TrayAvailability`, `ICON_SIZES`, `icon_rgba`, `RECOVERY_RETRY_DELAYS`, tray error types |
| `menu.rs` | `TrayAction`, `TrayMenuItem`, `TrayMenuModel` |
| `plan.rs` | `MenuEntry`, `PlanKey`, `KeyEquivalent`, `key_equivalent` |
| `native.rs` | `NativeTrayBackend`, `NativeTrayHandle`, `NativeTrayProvider` |
| `memory.rs` | `UnsupportedTrayBackend` |
| `shell_channel.rs` | `ShellIndicatorChannel` port to a shell extension, and the bounds of its indicator menu (`IndicatorLimits`) |
| `shortcut.rs` | `TrayShortcut`: hint shown on a menu entry; hints do not register shortcuts |
| `app_menu.rs` | Application main menu content (`AppMenuAction`, `AppMenuEntry`, `AppSubmenu`) |
| `tests.rs` | Unit tests of the tray provider contract |

## Subdirectories
| Directory | Purpose |
|---|---|
| `plan/` | Unit tests of the plan (see `plan/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The SNI/D-Bus tray lives in `tessera-ui-platform-freedesktop`, not here.
- Tray image bytes come from `../../assets/tray-rgba/` through `include_bytes!` in `../tray.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib tray`; `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^tray_menu::/)) or (binary(=ui_a) and test(/^tray_from_tree::/)) or (binary(=ui_b) and test(/^tray_node_action::/)) or (binary(=ui_d) and test(/^tray_menu_localization::/))'`.

## Dependencies

### Internal
`crate::toolkit`, `crate::preview::tiles`, `tessera-core`, `tessera-i18n`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
