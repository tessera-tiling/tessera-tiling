# crates/tessera-ui-platform-macos/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Source of the macOS OS services behind the `tessera-ui` ports: status item tray, `UserNotifications`, LaunchAgent autostart, the `NSApplication` run loop and main menu, layout thumbnails and the Accessibility trust probe. Off macOS the AppKit calls stay inert and the crate still builds.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and exports; `unsafe` allowed per module that calls AppKit, Foundation or Core Foundation. |
| `tray.rs` | `NativeStatusBarBackend` behind `tessera_ui::NativeTrayBackend`; each backend owns its status item bound to the main thread. |
| `notification.rs` | `UserNotificationCenterBackend` over `UNUserNotificationCenter`. |
| `autostart.rs` | Login-item support: declares `agent`, `backend`, `service`; `LaunchdServiceManager`. |
| `runloop.rs` | `NSApplication` loop, `NSTimer` scheduling and wake triggers. |
| `app_menu.rs` | Main menu, fatal alert, application language. |
| `reopen.rs` | Second-launch hand-off. |
| `thumbnail.rs` | `NSImage` drawing primitives and the menu thumbnail. |
| `permission.rs` | `SystemProbe` (`PermissionProbe`) and `accessibility_trusted` (`AXIsProcessTrusted*`). |
| `appearance.rs` | Application-wide `NSAppearance` (macOS only). |
| `error.rs, fault.rs` | `NativeError`; the fault port (`FaultSource`) a caller injects to force native failures. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `autostart/` | LaunchAgent plist, `launchctl` service, native backend (see `autostart/AGENTS.md`) |
| `tray/` | Status icons and the `NSStatusItem` realization (see `tray/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Mechanism only: no notification, tray or autostart policy and no Fluent ids (the crate charter in `../AGENTS.md` applies).
- Every `unsafe` block has a `SAFETY` comment; AppKit views and the status item stay on the main thread.
- Public APIs only: no `CGS*` or undocumented selectors. Do not use a bundle id other than the one in the root `AGENTS.md` macOS Accessibility rule when a run needs Accessibility.
- Off macOS keep a `cfg(not(target_os = "macos"))` stub or empty behaviour so the crate builds on every host.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-macos` (no window needed). Lint: `cargo clippy --target aarch64-apple-darwin -p tessera-ui-platform-macos -- -D warnings`.

## Dependencies

### Internal
`tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-tables`.

### External
`objc2` family (`objc2-app-kit`, `objc2-foundation`, `objc2-core-foundation`, `objc2-user-notifications`, `objc2-service-management`), `block2`, `dispatch2`, `plist`, `serde`, `tempfile`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
