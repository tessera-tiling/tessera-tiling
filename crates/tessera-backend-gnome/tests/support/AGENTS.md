# crates/tessera-backend-gnome/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test doubles shared by the GNOME integration tests: fake Shell extensions on real Unix sockets, scripted peers and wire DTO factories.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Declares `hotkey_shell`, `scripted_peer`, `tick`; `MockPeerVerifier` |
| `hotkey_shell.rs`, `workspace_shell.rs` | Fake extensions for hotkeys and workspace/inspection (`workspace_shell.rs` is included by `../gnome_behavior.rs` by path) |
| `scripted_peer.rs` | Socketpair peer with handshake acknowledgement |
| `tick.rs` | Drives a driver until a condition holds, waiting on what the driver offers |
| `test_env.rs` | Live-session guard (included by `../gnome_behavior.rs` by path) |

The wire DTO factories, `fake_shell`, `indicator_shell`, `peer` frame I/O and `gnome_live` helpers live in `tessera_backend_gnome::doubles` (`src/doubles/`, behind the `test-doubles` feature).

## For AI Agents

### Working In This Directory
Not a test target; included by the test binaries. `gnome_live.rs` (in `tessera-backend-test-support`) still calls `thread::sleep` (recorded in the charter).

### Testing Requirements
Exercised by the targets in `../AGENTS.md`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
