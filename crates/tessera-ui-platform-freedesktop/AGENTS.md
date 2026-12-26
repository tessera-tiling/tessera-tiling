# tessera-ui-platform-freedesktop

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-ui-platform-freedesktop` is the Linux FreeDesktop mechanism adapter for Tessera's user interface (`#![cfg(target_os = "linux")]`, `#![forbid(unsafe_code)]`). It implements the toolkit-neutral ports of `tessera-ui` for the StatusNotifierItem system tray (`ksni`), the GNOME panel indicator, Desktop Notifications (`notify-rust`), and XDG and systemd user session autostart. These are desktop-bus and XDG mechanisms, not toolkit widgets. It holds no toolkit code. It holds no policy except the known deviation in its autostart files. On non-Linux targets this crate compiles empty, so `tessera-ui` never carries `ksni` or `notify-rust`.

This crate must obey `tessera-ui`: it must decide nothing and hold no rule of its own (root `AGENTS.md`, "The neutral crates decide, the adapters obey"). A rule that it still holds is a known deviation, never a model for new code.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Module list and public exports; Linux-only gate.|
|`src/tray.rs`|`FreedesktopTrayHost`, the one `TrayHost` of a Linux session; re-exports the tray providers and the Flatpak probe.|
|`src/tray/provider.rs`|`SniTrayBackend` and `sni_tray_provider()`: the StatusNotifierItem service `tessera-ui` drives.|
|`src/tray/item.rs`|The `ksni` item published on the session bus.|
|`src/tray/menu.rs`|Maps the neutral menu model onto dbusmenu entries.|
|`src/tray/pixmap.rs`|ARGB32 icon pixmaps and PNG layout thumbnails.|
|`src/tray/gnome.rs`, `src/tray/gnome/{model,wire}.rs`|Tray provider for the panel indicator that the GNOME Shell extension draws, over the `tessera_ui::tray::ShellIndicatorChannel` port; the indicator model and limits (`model`), and the wire items of its menu (`wire`).|
|`src/notification.rs`, `src/notification/`|`SystemNotificationBackend` over `org.freedesktop.Notifications`, capability probing (the body is escaped by `tessera_ui::notification::notification_body`); `DeliveryBreaker` in `notification/breaker.rs`; a notice with buttons and the wait for its answer in `notification/answer.rs`.|
|`src/autostart.rs`, `src/autostart/provider.rs`|`XdgSystemdAutostart`: the XDG entry and the systemd user unit enabled and disabled as one.|
|`src/autostart/entry.rs`, `src/autostart/provider.rs`|Who owns a command line, the state, and the edit the entry gets. Known deviation: these rules belong in `tessera-ui`.|
|`src/autostart/entry.rs`|The XDG autostart entry and the application-menu entry copy.|
|`src/autostart/systemd.rs`|`systemctl --user` behind the `ServiceManager` seam, and the unit Tessera renders.|
|`src/autostart.rs`|`ServiceError` and the module re-exports.|
|`src/desktop_entry.rs`|`DesktopEntry` parsing and `DesktopEntryError`.|
|`src/atomic_write.rs`|`write_atomically`: crash-safe temp-file-and-rename.|
|`src/icon_dir.rs`|`registered_icon_dir`: the registered extension icons as loose SVG files for the GTK and Qt icon search paths.|
|`src/translation.rs`|The icon-theme names that convert the drawn values of `tessera-ui`.|
| `tests/autostart_contract.rs`, `tests/tray_peer.rs`, `tests/peer_factory.rs` | Port contract tests that need no session bus. |
| `tests/smoke_tray.rs` | Live StatusNotifierWatcher and bus resilience tests (ignored; isolated D-Bus harness). |
|`Cargo.toml`|Manifest; every dependency is Linux only.|
| `examples/tray_preview.rs` | Publishes the real tray item and its menu and keeps it there until the file named by `TESSERA_PREVIEW_DONE` appears. |
| `examples/notification_preview.rs` | Posts the real layout notice through the session bus notification service and stays alive until `TESSERA_PREVIEW_DONE` appears. |

## Owns

- `src/tray.rs` and `src/tray/{item,menu,pixmap,provider}.rs`: `SniTrayBackend` and `sni_tray_provider()` implementing `tessera_ui::tray::NativeTrayBackend` over D-Bus `StatusNotifierItem` (`ksni`): the published item, the dbusmenu mapping of the tray tree (order, groups, shortcut hints and attention come from the tree; the item is `NeedsAttention` while the root carries a reason), ARGB pixmap conversion, PNG layout thumbnails, and Flatpak sandbox detection (`running_in_flatpak_sandbox`). `SniTrayBackend` and `SystemNotificationBackend` are also the tray and notifier peers that the GTK and Adwaita factories return for `tray_menu` and `notification` nodes; the Qt factory wraps them in `QtTray` and `QtNotifier`.
- `FreedesktopTrayHost` (`src/tray.rs`): the one `tessera_ui::TrayHost` of a Linux session (the offered panel indicator first, then the StatusNotifierItem tray, and the system notification). The GTK and Qt runtimes and the headless runtime of `tessera-app` hold one and forward their `TrayHost` to it.
- `src/notification.rs`: `SystemNotificationBackend` implementing `tessera_ui::notification::NativeNotificationBackend` over `org.freedesktop.Notifications` (`notify-rust`), posting the card the notification tree declares (summary, body, icon symbol) and taking the display time from the drawn values; server capability probing (`body-markup`), escaping of the body through `tessera-ui`, and the `DeliveryBreaker` that stops a delivery from blocking on a silent bus server. A notice with buttons goes through `notification/answer.rs` (`dbus`): only the server that answered `Notify`, and that the bus names as the owner of the service, can start its action or close it, and the wait ends when that server loses the bus name. The questions about the capabilities and the name of the server use the same check. The bus is not trusted: never read an answer without its sender.
- `src/autostart.rs` and `src/autostart/{provider,entry,systemd}.rs`: `XdgSystemdAutostart` implementing `tessera_ui::autostart::AutostartProvider`, XDG autostart `.desktop` entry management, `systemctl --user` unit control (`ServiceManager`, `Systemctl`), and `ServiceError`.
- `src/desktop_entry.rs` and `src/atomic_write.rs`: `[Desktop Entry]` parsing (`DesktopEntry`, `DesktopEntryError`) and crash-safe temp-file-and-rename persistence (`write_atomically`).
- Exclusive dependency boundary: this crate is the only workspace member allowed to depend on `ksni`, `notify-rust` and `dbus`.

## Subdirectories

| Directory | Purpose |
|---|---|
| `examples/` | Preview binaries that put the real tray item and the real notification on the session bus for screen capture. Linux only; they are fixtures, not part of the shipped application |
| `src/` | Adapter source (see `src/AGENTS.md`) |
| `tests/` | Contract and live tests (see `tests/AGENTS.md`) |

## `tessera-ui` commands, this crate obeys
Obeys `tessera-ui` (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*): this crate only picks the native widget that obeys.

- No new literal for a size, colour, font or icon, and no branch for one page or one control id. Check the diff for both before you commit.

## Must not

- Hold tray, notification, or autostart policy (when to notify, what text to display, or how layout frames are arranged). `tessera-ui` and `tessera-core` own those rules.
- Call the process-global localizer or pick Fluent catalog message ids inside mechanism errors. Return typed causes and let `tessera-app` localize them.
- Overwrite or delete a user's foreign `.desktop` autostart file or foreign systemd user unit. Verify ownership before mutating.
- Reach into sibling crates' `assets/` directories with relative `include_bytes!("../../...")` paths.
- Depend on `tessera-config`, any `tessera-backend*` crate or `tessera-app`, or read `std::env` in production code.
- Use `AppError`, `Result<_, String>`, or hand-written `Display` and `Error` implementations.

## Error model

- `DesktopEntryError` (`src/desktop_entry.rs`, `#[derive(thiserror::Error)]`): reports `MissingGroup`, `MalformedLine(usize)`, and `MissingKey(String)`.
- `ServiceError` (`src/autostart.rs`, `#[derive(thiserror::Error)]`): reports `Io`, `ExitStatus(Option<i32>)`, `Detail(String)`, `Path(PathBuf)`, `EntryExec`, `UnitState(String)`, and `Timeout`.
- Port boundary: maps mechanism failures into the neutral port error enums of `tessera-ui` (`tessera_ui::tray::TrayError`, `tessera_ui::notification::NotificationError`, and `tessera_ui::autostart::AutostartError`). Never name `AppError` or return `Result<_, String>`. `tessera-app` converts port errors into `AppError` and resolves localized strings through `tessera-i18n`.

## Where new code goes

- `StatusNotifierItem` D-Bus mechanism, `org.freedesktop.Notifications` delivery, XDG `.desktop` entry parsing, `systemctl --user` execution, and atomic file writes on Linux: here.
- Neutral tray menu models, layout thumbnail raster math, and the neutral autostart state and port traits: `tessera-ui`. The autostart rules in `src/autostart/entry.rs` and `src/autostart/provider.rs` belong there too (known deviation); add no new one here.
- Composition root wiring, CLI service verbs, and error localization: `tessera-app`.
- `examples/`: Preview harnesses may read environment variables (`TESSERA_PREVIEW_DONE`); production code in `src/` must not. Run only against a private session bus, never the owner's. Tests: `cargo check -p tessera-ui-platform-freedesktop --examples`.

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`, `tessera-ui`; dev only: `tessera-settings`, `tessera-ui-test-support`, `tessera-ui-linux-test-support` (`freedesktop::FakeServiceManager`, `SHIPPED`)
- External (tray and notifications, only here): `ksni`, `notify-rust`, `dbus`
- External: `freedesktop-desktop-entry`, `png`, `serde`, `serde_json`, `tempfile`, `thiserror`, `tracing`; dev only: `futures-lite`, `zbus`

## Testing and focal commands

- Test adapter behavior and D-Bus contracts, never production source text or shipped packaging files.
- Unit, contract, and menu-mapping tests run without a session bus:
  `cargo nextest run --locked -p tessera-ui-platform-freedesktop --lib --test autostart_contract`
- Live `StatusNotifierWatcher` and bus resilience tests MUST run inside the isolated D-Bus harness:
  the `dbus-no-watcher` live session runs `cargo nextest run --locked -p tessera-ui-platform-freedesktop --test smoke_tray --run-ignored only`
- Live notification daemon (`dunst`) tests run under the `dbus-notify` profile:
  the `dbus-notify` live session runs `cargo nextest run --locked -p tessera-ui-platform-freedesktop --test smoke_notification_dbus --run-ignored only` (in-test daemon coverage lives in `tests/notification_dbus.rs`)

## Known deviations

- Delete source-scanning, constant-echo, and duplicate locale label tests in `src/notification.rs`, `src/tray/`, `tests/autostart_contract.rs`, and `tests/smoke_tray/resilience.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
