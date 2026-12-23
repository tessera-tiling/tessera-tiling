# crates/tessera-backend-gnome/src/doubles

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Doubles of the GNOME Shell extension, declared inline as `doubles` in `../lib.rs` and compiled only with the `test-doubles` feature.

## Key Files
| File | Description |
|---|---|
| `fake_shell.rs` | A fake extension on a real Unix socket that can crash and leave its socket file behind |
| `indicator_shell.rs` | A fake extension that records the panel indicator it was told to draw and pushes activation events |
| `peer.rs` | Frame send and receive and handshake acknowledgements for scripted peers |
| `dto.rs` | `window_dto`, `output_dto`, `rect`: wire DTO builders |
| `transport.rs` | `submitted`: the bridge transport over a test's own client |
| `gnome_live.rs` | Helpers of the live Shell tests: client windows, polling, extension client and Shell D-Bus controls |
| `gnome_pointer.rs` | `Pointer`: the pointer of a live Shell, moved through RemoteDesktop; `ShellState`: what holds its input, printed when a test fails |
| `shell_process.rs` | Shell processes of this user read from `/proc`, and the display of its Xwayland |

## For AI Agents

### Working In This Directory
No shipped target enables `test-doubles`. A new module is declared inside `pub mod doubles` in `../lib.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test contract --test gnome_behavior`.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-bridge`, `tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
