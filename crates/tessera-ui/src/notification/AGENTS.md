# crates/tessera-ui/src/notification

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Notification abstraction: the delivery strategy, native backends, the notifier that routes a notice to the system or the HUD, the body text rule and typed errors.

## Key Files
| File | Description |
|---|---|
| `../notification.rs` | Module doc and notification deadlines |
| `strategy.rs` | `NotificationStrategy`, `HudNotificationStrategy`, and native delivery decisions |
| `breaker.rs` | `DeliveryBreaker`: admission and recovery after a stalled send |
| `backend.rs` | `NativeNotificationBackend`, availability and access types, `UnsupportedNotificationBackend`, `InMemoryNotificationBackend` |
| `notifier.rs` | `Notifier`: routes a notice to the system strategy or the HUD |
| `body.rs` | `notification_body`: the body a desktop server receives |
| `error.rs` | `NotificationError` |
| `tests.rs` | Unit tests of the module |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Errors are the `thiserror` enum in `error.rs`; the composition root maps them to message ids.
- Delivery mechanisms (D-Bus, `UserNotifications`, toasts) belong in provider crates, not here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --all-features`; `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^notification::/)) or (binary(=ui_d) and test(/^notification_dispatch::/)) or (binary(=ui_c) and test(/^notification_tree::/))'`.

## Dependencies

### Internal
`crate::hud`, `crate::toolkit`, `tessera-i18n`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
