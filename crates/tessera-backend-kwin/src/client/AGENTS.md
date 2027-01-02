# crates/tessera-backend-kwin/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The daemon-side facade over the D-Bus service: `KWinIpcClient`, snapshot assembly, operation submission and interactive pick state.

## Key Files
| File | Description |
|---|---|
| `../client.rs` | `KWinIpcClient` |
| `endpoint.rs` | The bus connection that serves the script: claimed, served again from the session tick after the bus closed it, given up at a quit |
| `snapshot.rs` | Page decoding and assembly (256 windows per page), output geometry records; the sequence-gap gate is driven from `../client.rs` and `../service.rs` |
| `submit.rs` | Operation submission and outcome decoding |
| `settle.rs` | Daemon-owned settlement: the watch armed before a command, the signals the script pushes after its answer, judged by `tessera_backend::confirm` under the daemon's deadline; its tests are in `settle/tests.rs` |
| `pick.rs` | Click-pick state; its durations come from `tessera_backend::timing` |
| `bridge.rs` | `KwinBridgeClient`: the bridge compositor client and window operations over `KWinIpcClient` |
| `wake.rs` | Tells the running KWin script that a new Tessera has started, and drops the late duplicate key press |

## For AI Agents

### Working In This Directory
Commands reach the script only as replies to parked `Poll` calls under the current epoch. `PICK_TICK` and `INTROSPECT_LIMIT` come from `tessera_backend::timing`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --test contract --test conformance_contract --test kwin_behavior` (private session bus).

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-bridge`, `../protocol.rs`, `../service.rs`.

### External
`zbus`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
