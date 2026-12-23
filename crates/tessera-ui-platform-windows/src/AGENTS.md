# crates/tessera-ui-platform-windows/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Source of the Windows OS service mechanisms behind the `tessera-ui` ports: tray, toasts, autostart, HUD window, the WinUI shell, the Win32 message-loop runtime, clipboard, single-instance mutex, fatal alert and GDI helpers. `lib.rs` declares one `pub mod` per service.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and exports; off Windows `forbid(unsafe_code)`. |
| `tray.rs` | Tray module root: declares `menu` and re-exports `Win32TrayHost` from `tray/host.rs`. |
| `notification.rs`, `notification/app_notification.rs` | `AppNotificationPayload` and Windows App SDK `AppNotificationManager` delivery. |
| `autostart.rs` | `WindowsRegistryBackend` trait, `WindowsRegistryRunAutostartProvider`, `WindowsServiceManager`, `InMemoryWindowsRegistryBackend` (test-support), run-command helpers. |
| `hud.rs` | `Win32HudSurface` and HUD parts. |
| `shell.rs` | Process-wide WinUI shell: `start_shell`, `open_window`, `shell_available`, `take_failures`, `take_first_failure`. |
| `runtime.rs` | Re-exports the message-loop `Runtime`; a no-op runtime off Windows. |
| `clipboard.rs`, `process.rs` | Clipboard writes; `process.rs`: the single-instance named mutex and the fatal-start message box. |
| `render/gdi.rs`, `render/text.rs`, `window.rs`, `util.rs`, `guard.rs` | GDI wrappers and text measurement, window-class registration and message pump, unit conversion (`to_logical`), panic guards (`guarded_winui`). |
| `app_icon.rs`, `render.rs`, `appearance.rs` | Embedded `ICO`, SVG miniature painter (`render.rs`, parent of `gdi` and `text`), system appearance and accent queries (`WindowsEnvironmentAppearance`). |
| `error.rs` | `Win32UiError`, `WinUiCallbackFailure`, `NativeFailure`, `Win32NativeError`, `WinUiBootstrapError`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `autostart/` | Live Registry backend (see `autostart/AGENTS.md`) |
| `hud/` | HUD staging and overlay window (see `hud/AGENTS.md`) |
| `runtime/` | Win32 message-loop runtime (see `runtime/AGENTS.md`) |
| `shell/` | WinUI shell, probe and lifetime (see `shell/AGENTS.md`) |
| `tray/` | Tray host, menu plan, flyout, icons (see `tray/AGENTS.md`) |
| `notification/` | `app_notification.rs`: toast delivery through `AppNotificationManager` |
| `render/` | GDI drawing guards and text measurement (see `render/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Keep policy out: this crate realizes plans and values from `tessera-ui`. Never depend on a `tessera-ui-*` provider, `tessera-app`, `tessera-config` or `tessera-backend*`; never read `std::env`.
- Every `unsafe` block carries a `SAFETY` comment; no GDI handle leaks; no panic unwinds across a Win32 callback (use `guard`).
- New failures extend the `thiserror` enums in `error.rs`; ports convert them to the `tessera-ui` port errors.
- Put pure logic (menu plan, staging, probe decision) in code that compiles without Win32 so it tests on any host.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows`; cross lint `cross clippy --target x86_64-pc-windows-msvc -p tessera-ui-platform-windows`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-ui`, `tessera-ui-tables`.

### External
`thiserror`, `tracing`; on Windows `windows`, `windows-registry`, `windows-reactor` (`windows-reactor-pre`), `winappsdk-notifications`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
