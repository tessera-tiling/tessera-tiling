# tessera-ui-platform-windows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

The Windows OS service mechanisms of Tessera's user interface: the notification-area tray and its WinUI `MenuFlyout`, the Windows App SDK `AppNotificationManager` toast backend, the Registry `Run` autostart provider, the HUD overlay window, the Win32 message-loop runtime (`SetTimer` / `PostMessageW`), clipboard writes, the folder chooser, the single-instance named mutex, the fatal-start message box, GDI text measurement, and appearance/key-capture adapters. They implement the toolkit-neutral ports of `tessera-ui` (`NativeTrayBackend`, `NativeNotificationBackend`, `AutostartProvider`, `HudSurface`, `Timers`) and decide no UI behaviour. `tessera-ui-windows` and `tessera-ui-iced` both consume them, so no provider depends on another. It is the non-provider Windows counterpart of `tessera-ui-platform-freedesktop` and `tessera-ui-platform-macos`.

`unsafe` Win32 FFI is used here; off Windows `#![cfg_attr(not(windows), forbid(unsafe_code))]` applies. Every `unsafe` block carries a `SAFETY` comment.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Owns

- `src/tray.rs`, `src/tray/`: `Win32TrayHost` (`NativeTrayBackend`, `NativeNotificationBackend`), menu planning, layout thumbnails, `.ico`/PNG encoding, and WinUI `MenuFlyout` declaration (`flyout.rs`).
- `src/notification.rs`, `src/notification/app_notification.rs`: `AppNotificationPayload` and Windows App SDK `AppNotificationManager` delivery.
- `src/autostart.rs`, `src/autostart/registry.rs`: `WindowsRegistryRunAutostartProvider`, and `NativeWindowsRegistryBackend`.
- `src/hud.rs`, `src/hud/stage.rs`, `src/hud/window.rs`: `Win32HudSurface`, monitor/DPI staging, and the WinUI overlay HUD card window.
- `src/shell.rs`, `src/shell/native.rs`, `src/shell/lifetime.rs`: the process-wide `windows-reactor` shell application owning the `NotifyIcon` and `HudWindow` and exposing a window-declarator slot for provider windows, plus the native WinUI runtime observations and anchor lifetime.
- `src/runtime.rs`, `src/runtime/native.rs`, `src/window.rs`: hidden Win32 message-loop window implementing `Timers`, wake triggers, and clipboard ownership.
- `src/folder.rs`: `choose_folder`, the modal folder chooser (`windows-pickers`) both Windows providers open over their own window.
- `src/clipboard.rs`, `src/process.rs`, `src/render/gdi.rs`, `src/render/text.rs`, `src/guard.rs`, `src/util.rs`, `src/app_icon.rs`, `src/render.rs`, `src/appearance.rs`, `src/error.rs`: shared OS mechanisms, panic guards, SVG miniature painter, system appearance/accent queries, and typed errors.

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Service mechanisms (see `src/AGENTS.md`) |
| `tests/` | Host-neutral integration tests (see `tests/AGENTS.md`) |
| `vendor/` | Vendored pre-release Windows crates consumed by path (see `vendor/AGENTS.md`) |

## `tessera-ui` commands, this crate obeys

This crate decides no position, size, colour, text or state. It receives the plan, tree or value from `tessera-ui` or a provider and realizes it with Windows APIs.

## Must not

- Depend on any `tessera-ui-*` provider crate (`tessera-ui-windows`, `tessera-ui-iced`) or `tessera-app`; Preferences windows, peers and widget trees stay in the provider crate.
- Hold notification, tray, HUD or autostart policy (when to notify, which text, which state): `tessera-ui` and `tessera-app` do.
- Leak GDI objects (`HDC`, `HBITMAP`, `HFONT`, `HBRUSH`) or unwind panics across Win32 callbacks.
- Read `std::env`, or depend on `tessera-config` or `tessera-backend*`.

## Error model

`Win32UiError`, `WinUiCallbackFailure`, `NativeFailure`, `Win32NativeError`, and `WinUiBootstrapError` (`src/error.rs`) derive `thiserror::Error`. `Display` is the catalog id and its data; `Win32NativeError` shows the text of an OS, thread or channel error as it is. Ports convert them into `tessera_ui::tray::TrayError`, `tessera_ui::notification::NotificationError`, `tessera_ui::autostart::AutostartError`, `tessera_ui::FatalAlertError`, or `tessera_ui::UiRuntimeFailure`. Never names `AppError` and never returns `Result<_, String>`.

## Where new code goes

- A Windows OS service or Win32/WinUI shell mechanism shared across providers, behind a `tessera-ui` port: here.
- WinUI 3 Preferences window, pages, peers and provider factory: `tessera-ui-windows`.
- Policy, models and ports: `tessera-ui`.

## Testing and focal command

- Host unit and contract tests (no window): `cargo nextest run --locked -p tessera-ui-platform-windows`
- Cross-target lint: `cross clippy --target x86_64-pc-windows-msvc -p tessera-ui-platform-windows`
- Cross-target check: `cross check --target x86_64-pc-windows-msvc -p tessera-ui-platform-windows`

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`, `tessera-ui`, `tessera-ui-tables`
- External (Windows): `windows`, `windows-pickers` (no default features), `windows-registry`, `windows-reactor` (`windows-reactor-pre`), `winappsdk-notifications`
- External: `thiserror`, `tracing`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
