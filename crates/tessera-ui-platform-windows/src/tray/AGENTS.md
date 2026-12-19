# crates/tessera-ui-platform-windows/src/tray

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The notification-area tray: the process-wide host, the menu plan, the WinUI `MenuFlyout`, the icon and the layout thumbnail. The parent `../tray.rs` declares `menu` and re-exports `Win32TrayHost`.

## Key Files
| File | Description |
|---|---|
| `host.rs` | `Win32TrayHost`: the backend the tray provider and the notifier share, and the notifier delivery. |
| `menu.rs` | The menu without Win32: labels, check marks, icon tooltip and the command chosen. |
| `flyout.rs` | Declares a `MenuPlan` as a WinUI `MenuFlyout`; opened through the shell icon `ApplicationContext::show_menu`. |
| `../tray.rs` | Module root and the notification icon without Win32: the tooltip (UTF-16 limit) and the `.ico` the reactor loads. |
| `thumbnail.rs` | The layout thumbnail of the flyout: `menu_thumbnail_plan` painted with `RgbaCanvasPainter` and encoded as PNG. |

## For AI Agents

### Working In This Directory
- The tree from `tessera-ui` decides order, labels, state and hints; `menu.rs` and `flyout.rs` realize them and add none.
- Keep `menu.rs`, `../tray.rs` (icon part) and `thumbnail.rs` free of Win32 so they test on any host.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows`. Live popup tests: `cargo nextest run --locked -p tessera-ui-windows --test tray_popup_menu` on a Windows desktop.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
