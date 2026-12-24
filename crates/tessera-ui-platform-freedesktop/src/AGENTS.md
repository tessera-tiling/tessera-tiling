# crates/tessera-ui-platform-freedesktop/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of the FreeDesktop mechanisms behind the `tessera-ui` ports: StatusNotifierItem tray, GNOME panel indicator, Desktop Notifications, XDG and systemd user autostart, desktop entry parsing and atomic writes. The crate is empty off Linux (`#![cfg(target_os = "linux")]`).

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and public exports; Linux gate and `forbid(unsafe_code)`. |
| `tray.rs` | `FreedesktopTrayHost`, the one `TrayHost` of a Linux session; re-exports the tray providers and the Flatpak probe. |
| `notification.rs`, `notification/` | `SystemNotificationBackend`, `system_notification_provider`, capability probing, markup escaping; `notification/breaker.rs`: `DeliveryBreaker`; unit tests in `notification/tests.rs` and `notification/breaker/tests.rs`. |
| `autostart.rs` | `XdgSystemdAutostart` module root; re-exports `is_managed_autostart_entry`, `ServiceError`. |
| `contracts.rs` | Neutral `tessera-ui` desktop service implementations for Linux: `FreedesktopApplicationCatalog`, `UnixSingleInstanceGuard`, `LinuxSingleInstancePort`, `FreedesktopFatalAlert`. |
| `desktop_entry.rs` | `DesktopEntry` parsing and `DesktopEntryError`. |
| `atomic_write.rs` | `write_atomically`: crash-safe temp-file-and-rename. |
| `translation.rs` | Icon-theme names that convert the drawn values of `tessera-ui`. |
| `icon_dir.rs` | Writes the icons an extension registered as loose SVG files that a toolkit loads by name |
| `motion.rs` | The motion preference of the session, read from the settings portal |

## Subdirectories
| Directory | Purpose |
|---|---|
| `autostart/` | XDG entry, systemd unit and provider (see `autostart/AGENTS.md`) |
| `tray/` | StatusNotifierItem tray and GNOME indicator (see `tray/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- The crate charter in `../AGENTS.md` applies: no policy, no `AppError`, no `Result<_, String>`, no `std::env`, no hand-written `Display`.
- Never overwrite or delete a foreign `.desktop` autostart file or systemd user unit; verify ownership first.
- Port failures map to `tessera_ui::tray::TrayError`, `notification::NotificationError` and `autostart::AutostartError`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-freedesktop --lib --test autostart_contract` (no session bus). Live notification tests: `cargo nextest run --locked -p tessera-ui-platform-freedesktop --run-ignored only` under the `dbus-notify` profile.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-ui`.

### External
`ksni`, `notify-rust`, `png`, `serde`, `serde_json`, `tempfile`, `thiserror`, `tracing`, `freedesktop-desktop-entry`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
