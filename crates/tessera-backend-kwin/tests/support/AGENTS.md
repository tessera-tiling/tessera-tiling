# crates/tessera-backend-kwin/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Fixtures shared by the KWin test binaries.

## Key Files
| File | Description |
|---|---|
| `fake_script.rs` | Bus harness: the daemon serves the interface, the test plays the script |
| `origin.rs` | Peer gate admitting the connection that owns `org.kde.KWin` |
| `node_script.rs` | Runs a `tests/js` harness under `node` against the shipped script |
| `script_behavior.rs` | Shared output contract for the script |
| `kwin_live.rs`, `test_env.rs` | Live-session helpers and guard for the `kwin-wayland` profile |

## For AI Agents

### Working In This Directory
Shared by `#[path]` or `mod` from several test binaries; not test targets themselves.

### Testing Requirements
Exercised by the targets in `../AGENTS.md`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
