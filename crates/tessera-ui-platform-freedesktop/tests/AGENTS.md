# crates/tessera-ui-platform-freedesktop/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Integration tests of the FreeDesktop adapter. Most need no session bus; the live ones are `#[ignore]` and run in an isolated D-Bus harness.

## Key Files
| File | Description |
|---|---|
| `autostart_contract.rs, autostart_provider.rs, unit_render.rs, systemctl.rs, desktop_entry.rs` | Autostart provider, unit rendering, `systemctl --user` mechanism and the desktop entry parser over fakes. Their `FakeServiceManager` comes from `tessera-ui-linux-test-support`. |
| `tray_peer.rs, tray_menu.rs, tray_item.rs, peer_factory.rs, gnome_indicator_provider.rs` | Tray item properties, the neutral menu mapped onto ksni entries (`tray_internals`), peer realization and inventory, GNOME indicator provider. |
| `smoke_tray.rs` | Live StatusNotifierWatcher and reconnection tests against a private session bus (`#[ignore]`). |
| `icon_dir.rs` | Registered extension icons become SVG files under their names |
| `notification_dbus.rs` | Notification delivery to an in-test server on a private `dbus-daemon` |
| `smoke_notification_dbus.rs` | Live delivery over two D-Bus buses, read back from `dunst` (`dbus-notify` profile) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `support/` | Fakes and locks shared by `#[path]` includes (see `support/AGENTS.md`) |
| `smoke_tray/` | Cases of `smoke_tray.rs` (see `smoke_tray/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Tests drive adapter behaviour and D-Bus contracts, never production source text or packaging files.
- Live tests claim `org.kde.StatusNotifierWatcher`; they take the cross-process lock from `support/watcher_lock.rs` and must run only on a private bus.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-freedesktop`; live: run `cargo nextest run --locked -p tessera-ui-platform-freedesktop --test smoke_tray --run-ignored only` in the `dbus-no-watcher` test harness.

## Dependencies

### Internal
`tessera-ui`, `tessera-settings`, `tessera-ui-test-support` (conformance).

### External
`zbus`, `futures-lite`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
