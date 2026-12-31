# tessera-ui-platform-macos

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

The macOS service mechanisms of Tessera's user interface: the `NSStatusItem` tray, the `UserNotifications` backend, the LaunchAgent autostart, the `NSApplication` run loop with its main menu and reopen hand-off, and the layout thumbnails drawn with `NSImage`. They implement the toolkit-neutral ports of `tessera-ui` (`NativeTrayBackend`, `NativeNotificationBackend`, `AutostartProvider` through `NativeAutostartBackend`, `Timers` through the run loop) and decide no UI behaviour. `tessera-ui-macos` and `tessera-ui-iced` both consume them, so no provider depends on another. It is the non-provider counterpart of `tessera-ui-platform-freedesktop`.

`unsafe` is used here: `#![deny(unsafe_code)]` with an `allow` per module that calls AppKit, Foundation or Core Foundation, and a `SAFETY` comment on every block.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns

- `Cargo.toml`: the macOS framework features and the `[[test]]` targets.
- `src/tray.rs`, `src/tray/`: `NativeStatusBarBackend` (`NSStatusItem`, bound to the main thread), the status icons and the menu accelerators. Off macOS it reports itself unavailable.
- `src/notification.rs`: `UserNotificationCenterBackend` over `UNUserNotificationCenter`: authorization read before every post, a refusal as a typed error.
- `src/autostart/`: the LaunchAgent `.plist` (`agent.rs`), the `launchctl` service lifecycle (`service.rs`) and `NativeAutostartBackend` (`backend.rs`), written with atomic `tempfile` replacement.
- `src/runloop.rs`, `src/app_menu.rs`, `src/reopen.rs`: the `NSApplication` loop, `NSTimer` scheduling and wake triggers, the main menu, the fatal alert, the application language, and the second-launch hand-off.
- `src/thumbnail.rs`: the `NSImage` drawing primitives and the menu thumbnail. The notice thumbnail uses the provider's colour table and stays in `tessera-ui-macos`.
- `src/permission.rs`: `SystemProbe` (`PermissionProbe`) and `accessibility_trusted`, the `AXIsProcessTrusted*` calls.
- `src/appearance.rs`: the application-wide `NSAppearance` the core's theme choice sets.
- `src/error.rs`, `src/fault.rs`: `NativeError` and the fault seam that forces native failures in tests.

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Service mechanisms (see `src/AGENTS.md`) |
| `tests/` | LaunchAgent autostart tests and the live notification test (see `tests/AGENTS.md`) |

## `tessera-ui` commands, this crate obeys

This crate decides no position, size, colour, text or state. It receives the plan, the tree or the value from `tessera-ui` or the provider and draws or posts it.

## Must not

- Depend on any `tessera-ui-*` provider crate (`tessera-ui-macos`, `tessera-ui-iced`) or `tessera-app`; the colour table, the peers and the window code stay in `tessera-ui-macos`.
- Hold notification, tray or autostart policy (when to notify, which text, which state), or pick Fluent message ids. `tessera-ui` and `tessera-app` do.
- Use private macOS APIs (`CGS*`, undocumented selectors), or write a LaunchAgent `.plist` without atomic temporary-file replacement.
- Read `std::env`, or depend on `tessera-config` or `tessera-backend*`.

## Error model

`NativeError` (`src/error.rs`) and `ServiceError` (`src/autostart/service.rs`) derive `thiserror::Error`. `Display` is the catalog id and its data, except `ServiceError::Io` and `ServiceError::Autostart`, which show the text of their cause. The ports convert them into `tessera_ui::tray::TrayError`, `tessera_ui::notification::NotificationError` and `tessera_ui::autostart::AutostartError`. Never names `AppError` and never returns `Result<_, String>`.

## Where new code goes

- A macOS OS mechanism that more than one provider reuses, behind a `tessera-ui` port: here.
- AppKit widgets, peers, windows, the colour table and the HUD panel: `tessera-ui-macos`.
- Policy, models and ports: `tessera-ui`.

## Testing and focal command

- Unit and contract tests run on any macOS host without a window: `cargo nextest run --locked -p tessera-ui-platform-macos`.
- The live `launchctl` test (`smoke_launch_service`) is `#[ignore]`; it uses its own label and a temporary HOME.
- The live notification cases (`swap_picture_*` in the same target) are `#[ignore]` and run only in the signed Smoke bundle: `CARGO_TARGET_AARCH64_APPLE_DARWIN_RUNNER=$PWD/.github/workflows/packages/macos/smoke-test-runner.sh cargo nextest run --locked --profile tier4 --run-ignored only -p tessera-ui-platform-macos --test smoke_launch_service swap_picture`.
- The main-thread AppKit tests of the status item live in `tessera-ui-macos` (Tier 4) and follow the macOS Accessibility rule of the root `AGENTS.md`.
- Cross-target lint: `cargo clippy --target aarch64-apple-darwin -p tessera-ui-platform-macos -- -D warnings`

## Allowed dependencies

- Workspace: `tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-tables`
- External (AppKit family): `block2`, `dispatch2`, `objc2`, `objc2-app-kit`, `objc2-application-services`, `objc2-core-foundation`, `objc2-foundation`, `objc2-service-management`, `objc2-user-notifications`
- External: `plist`, `serde`, `tempfile`, `thiserror`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
