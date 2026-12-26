# crates/tessera-ui-windows/src/peers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The parts of `../peers.rs`, the WinUI 3 realization of a neutral tree.

## Key Files
| File | Description |
|---|---|
| `dialog.rs` | `WinUiSheetPeer` and `WinUiDialogPeer`: the sheet and confirmation dialog peers |
| `services.rs` | The tray and notification backends of a peer: both answer as unavailable; the Win32 loop of `tessera-ui-platform-windows` serves the tray and the notices |
| `tests.rs` | Unit tests of the peers |

## Subdirectories
| Directory | Purpose |
|---|---|
| `tree/` | The tree painter (see `tree/AGENTS.md`) |

## For AI Agents
- Structure, order, names and text come from `tessera-ui`; a peer does not decide them.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
