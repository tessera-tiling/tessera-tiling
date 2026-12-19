# crates/tessera-backend-gnome/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Command exchanges of `GnomeIpcClient` (declared in `../client.rs`) split by feature.

## Key Files
| File | Description |
|---|---|
| `link.rs` | The reader thread, reply matching and the exchange deadline; connect and disconnect |
| `snapshot.rs` | Snapshot pages, their assembly, outputs |
| `submit.rs` | Bridge commands mapped to extension commands, and Shell events mapped to bridge signals; the bridge judges the outcome |
| `bridge.rs` | `GnomeBridgeClient`: the bridge compositor client and window operations |
| `hotkey_exchange.rs` | Hotkey registration commands |
| `indicator_exchange.rs` | Indicator commands; the payload is opaque JSON (its menu model belongs to `tessera-ui-platform-freedesktop`) |

## For AI Agents

### Working In This Directory
Commands come only from the closed `GnomeCommand` enum in `../protocol.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test gnome_behavior`

## Dependencies

### Internal
`../client.rs`, `../protocol.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
