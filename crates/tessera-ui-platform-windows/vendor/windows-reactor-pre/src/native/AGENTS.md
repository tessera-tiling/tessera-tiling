# crates/tessera-ui-platform-windows/vendor/windows-reactor-pre/src/native

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Native WinUI 3 layer: bootstraps the application, binds WinUI types, hosts the notification-area icon and the transient menu, and implements the adapter that applies reconciled objects.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Module list and shared imports |
| `bootstrap.rs`, `app_shim.rs` | Windows App Runtime bootstrap and `Application` creation |
| `bindings.rs`, `generated.rs` | WinUI bindings and generated native glue |
| `local.rs` | Local helpers |
| `transient_menu.rs` | Transient menu host (checkable item, screen-anchored menu) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `app/` | Application object and run loop (see `app/AGENTS.md`) |
| `notifyicon/` | Notification-area icon (see `notifyicon/AGENTS.md`) |
| `winui/` | WinUI object adapter (see `winui/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Uses only public WinUI 3 and Win32 interfaces; do not introduce private COM IIDs or undocumented APIs.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
