# tessera-ui-windows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility
The Windows 11 native UI provider. The Preferences window is WinUI 3 (`windows-reactor`, `src/platform.rs`): it realizes the tree `tessera-ui` describes and registers its window inside the shared shell run owned by `tessera-ui-platform-windows`. Runtime availability checks (`tessera_ui_platform_windows::shell::probe`) decide from the manifest marker, the runtime files and the installed framework package whether WinUI 3 can run; without it the provider is refused with a typed reason and the start fails; a window that fails to open later shows a localized alert. There is never another window. Windows OS services (notification-area tray and flyout, AppNotification toasts, HUD overlay, Registry `Run` autostart, Win32 message-loop runtime, clipboard, single-instance mutex, fatal alert, GDI/FFI) live in `tessera-ui-platform-windows` and are consumed here, never reimplemented.
This crate keeps no state the core owns and sizes, spaces, text, colours, order, wrap, scroll and state come from `tessera-ui`. Known deviations: `PrefsMetrics`, `MONITOR_BORDER_DIP` and the sizes in the window chrome.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns
- `Cargo.toml`: the package manifest of the provider (`publish = false`).
- `runtime.rs`, `runtime/`: `Win32RuntimeAdapter` and `WinUiRuntimeAdapter` (wiring Preferences actions alongside the `tessera-ui-platform-windows` runtime, HUD, tray, and notifier). `lib.rs` only declares modules and re-exports.
- `provider.rs`; `profile.rs` (`WinUiProfile`, `WinUiTranslation` over `tessera_ui_tables::windows::Win32Translation`, `PrefsMetrics`); `hud.rs` (`WinUiSessionHud`); `peers.rs`, `peers/` (factory, peers, dialogs, services, and `peers/tree/`: the `Painter` that draws a neutral tree as WinUI controls); `preferences.rs`, `preferences/` (`WinUiThemePalette`, `pages.rs`, `paint.rs`, `svg.rs`, and `window/`: the window adapters and the WinUI 3 window component, chrome, confirmation dialog and live bridge).
- `platform.rs`, `platform/` (`theme.rs`, `accent.rs`, `folder.rs`, `window.rs`): the WinUI 3 host entry, the theme and accent bridges, the folder dialog, and the native window frame (Win32 subclass, DPI, sizes).

## Subdirectories

| Directory | Purpose |
|---|---|
| `examples/` | Preview binaries for capture evidence (see `examples/AGENTS.md`) |
| `src/` | Provider source (see `src/AGENTS.md`) |
| `tests/` | Host-neutral and live-window tests (see `tests/AGENTS.md`) |

## `tessera-ui` commands, this crate obeys
Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*); this crate only picks the native control that obeys.
- No visual literal outside the closed list of visual values in `tessera-ui-tables` (`windows.rs`).

## Must not
- Duplicate section tables, config keys, catalog IDs, offer rules or layout order from `tessera-ui`.
- Hold Windows OS services (tray, notifications, HUD, Registry `Run` autostart, message-loop runtime, clipboard, single-instance mutex, fatal alert): they belong to `tessera-ui-platform-windows`, which no provider reimplements.
- Read `std::env` or depend on `tessera-config`, `tessera-backend*`, or another UI provider crate.

## Error model
OS and shell failures (`Win32UiError`, `NativeFailure`, `Win32NativeError`, `WinUiBootstrapError`, `WinUiCallbackFailure`) live in `tessera-ui-platform-windows` and drain through `AppLifecycle::take_failures`; no hand-written `Display`.

## Testing
Focal: `cargo nextest run --locked -p tessera-ui-windows` (Windows-only tests are `#![cfg(windows)]`). Cross lint: `cross clippy --target x86_64-pc-windows-msvc -p tessera-ui-windows`. Tests check application behavior only.
`tests/peer_factory.rs` `every_swept_page_keeps_the_layout_invariants` (Windows only: GDI measures the text) checks every swept page against the layout invariants of `tessera_ui_test_support::conformance`.

## Dependencies
Workspace: `tessera-core`, `tessera-i18n`, `tessera-ui`, `tessera-ui-platform-windows`, `tessera-ui-tables`, `tessera-settings`. External: `tracing`, `windows`, `windows-reactor`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
