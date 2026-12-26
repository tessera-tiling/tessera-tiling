# crates/tessera-ui-platform-freedesktop/src/tray

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The StatusNotifierItem tray and the GNOME panel indicator provider. `../tray.rs` holds `FreedesktopTrayHost`.

## Key Files
| File | Description |
|---|---|
| `provider.rs` | `SniTrayBackend` and `sni_tray_provider()`: the StatusNotifierItem service `tessera-ui` drives. |
| `item.rs` | The `ksni` item published on the session bus. |
| `menu.rs` | Maps the neutral menu model onto dbusmenu entries. |
| `pixmap.rs` | ARGB32 icon pixmaps and PNG layout thumbnails. |
| `gnome.rs` | Tray provider for the indicator the GNOME Shell extension draws, over `tessera_ui::tray::ShellIndicatorChannel`; chosen only while the extension announces it, otherwise `spawn` declines with `Unsupported`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `gnome/` | Indicator model and wire items (see `gnome/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Order, groups, shortcut hints and attention come from the tray tree; the item is `NeedsAttention` while the root carries a reason.
- Only the backend, the provider and the Flatpak probe are exported.
- GNOME indicator limits come from the channel (`ShellIndicatorChannel::limits`), which the composition root builds from `tessera-backend`; the composition root test asserts that they equal the shipped extension policy.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-freedesktop --lib` and `--test tray_peer --test peer_factory --test gnome_indicator_provider` (no session bus). Live: `cargo nextest run --locked -p tessera-ui-platform-freedesktop --test smoke_tray --run-ignored only` in the isolated D-Bus harness.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
