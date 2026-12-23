# crates/tessera-ui-platform-windows/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
One test binary with the behaviour of the crate modules, through its public API.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Root of the `src_units` binary. |
| `appearance.rs` | Platform contracts that run without a window, high contrast and key capture. |
| `runtime_native.rs` | Windows only. Message-loop runtime: wake triggers on the UI thread and their unregistration. |
| `tray_menu.rs` | Tray popup menu planning and the layout-reset dialog. |

## For AI Agents
- Use only the public API of the crate.
- `cargo nextest run --locked -p tessera-ui-platform-windows --test src_units`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
