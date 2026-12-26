# crates/tessera-app/src/platform/control

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the local control port in `../control.rs`.

## Key Files
| File | Description |
|---|---|
| `wire.rs` | `WireCommand`: the JSON line of one control command, as the client writes it and the port reads it. |
| `transport.rs` | The port socket: a Unix domain socket in the runtime directory, or a loopback TCP port elsewhere. |
| `tests.rs` | Unit tests: wire round trips, replies and requests that cross the port. |
| `tests/runtime_folder.rs` | Unit tests for Linux and macOS: the folders the port refuses, and every command through the folder of the system in a private home. |

## For AI Agents

### Working In This Directory
- A new command needs both directions in `wire.rs` (`to_json_line`, `parse_line`) and a round-trip test.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib platform::control`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
