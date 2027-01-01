# crates/tessera-ui-platform-windows/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of the Windows OS service mechanisms behind the `tessera-ui` ports: tray, toasts, autostart, HUD window, the WinUI shell, the Win32 message-loop runtime, clipboard, single-instance mutex, fatal alert and GDI helpers. `lib.rs` declares one `pub mod` per service.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and exports; off Windows `forbid(unsafe_code)`. |
| `tray.rs` | Tray module root: declares `menu` and re-exports `Win32TrayHost` from `tray/host.rs`. |
| `notification.rs`, `notification/app_notification.rs` | `AppNotificationPayload` and Windows App SDK `AppNotificationManager` delivery. |
| `autostart.rs` | `WindowsRegistryBackend` trait, `WindowsRegistryRunAutostartProvider`, run-command helpers. |
| `hud.rs` | `Win32HudSurface` and HUD parts. |
| `shell.rs` | Process-wide WinUI shell: `start_shell`, `open_window`, `shell_available`, `take_failures`, `take_first_failure`. |
| `runtime.rs` | Re-exports the message-loop `Runtime`; a no-op runtime off Windows. |
| `folder.rs` | `choose_folder`: the modal folder chooser over the window of a provider, `cfg(windows)`. |
| `clipboard.rs`, `process.rs` | Clipboard writes; `process.rs`: the single-instance named mutex and the fatal-start message box. |
| `render/gdi.rs`, `render/text.rs`, `window.rs`, `util.rs`, `guard.rs` | GDI wrappers and text measurement, window-class registration and message pump, unit conversion (`to_logical`), panic guards (`guarded_winui`). |
| `app_icon.rs`, `render.rs`, `appearance.rs` | Embedded `ICO`, SVG miniature painter (`render.rs`, parent of `gdi` and `text`), system appearance and accent queries (`WindowsEnvironmentAppearance`). |
| `error.rs` | `Win32UiError`, `WinUiCallbackFailure`, `NativeFailure`, `Win32NativeError`, `WinUiBootstrapError`. |
| `autostart/registry.rs` | `NativeWindowsRegistryBackend`: the live `HKCU\...\Run` backend (`windows-registry`), `cfg(windows)`. |
| `runtime/native.rs` | Message-loop runtime: timers via `SetTimer`, `register_wake` via `PostMessageW`, callbacks run on the UI thread. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `autostart/` | The live Windows Registry backend of the `Run` autostart provider. The provider and the `WindowsRegistryBackend` trait live in the parent `autostart.rs`; the in-memory test double is in `tests/registry_run_contract.rs` |
| `hud/` | HUD staging and overlay window (see `hud/AGENTS.md`) |
| `runtime/` | The hidden Win32 message-loop window behind the `Timers` port and wake triggers |
| `shell/` | WinUI shell, probe and lifetime (see `shell/AGENTS.md`) |
| `tray/` | Tray host, menu plan, flyout, icons (see `tray/AGENTS.md`) |
| `notification/` | `app_notification.rs`: toast delivery through `AppNotificationManager` |
| `render/` | Windows-only submodules of `render.rs`: GDI drawing and text measurement |

## For AI Agents

### Working In This Directory
- Keep policy out: this crate realizes plans and values from `tessera-ui`. Never depend on a `tessera-ui-*` provider, `tessera-app`, `tessera-config` or `tessera-backend*`; never read `std::env`.
- Every `unsafe` block carries a `SAFETY` comment; no GDI handle leaks; no panic unwinds across a Win32 callback (use `guard`).
- New failures extend the `thiserror` enums in `error.rs`; ports convert them to the `tessera-ui` port errors.
- Put pure logic (menu plan, staging, probe decision) in code that compiles without Win32 so it tests on any host.
- `autostart/`: Only the Registry mechanism belongs here; when to enable autostart and which command line is policy from `tessera-ui` / `tessera-app`. Do not overwrite a `Run` value Tessera does not own (`is_managed_windows_run_value` in `autostart.rs` decides). Tests: `cargo nextest run --locked -p tessera-ui-platform-windows --test registry_run_contract` (drives the in-memory backend that the test itself declares).
- `render/`: Every `unsafe` block needs a `SAFETY` comment. `draw_text` draws nothing for empty text: an empty slice crashes `DrawTextW`. Keep that guard. `cross check --target x86_64-pc-windows-msvc -p tessera-ui-platform-windows`
- `runtime/`: Callbacks run on the UI thread only; a trigger before the loop starts or after it ends must neither panic nor run elsewhere. Off Windows the parent `runtime.rs` exposes a no-op runtime. Tests: `cargo nextest run --locked -p tessera-ui-platform-windows`. The wake behaviour is tested live by `cargo nextest run --locked -p tessera-ui-windows --test wake_registration` on Windows.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows`; cross lint `cross clippy --target x86_64-pc-windows-msvc -p tessera-ui-platform-windows`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-ui`, `tessera-ui-tables`.

### External
`thiserror`, `tracing`; on Windows `windows`, `windows-pickers`, `windows-registry`, `windows-reactor` (`windows-reactor-pre`), `winappsdk-notifications`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
