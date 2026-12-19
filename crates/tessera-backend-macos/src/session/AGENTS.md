# crates/tessera-backend-macos/src/session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
`MacOsAxSession`, the `SessionDriver` of the macOS adapter, split by facet.

## Key Files
| File | Description |
|---|---|
| `../session.rs` | `MacOsAxSession` driver and facet wiring |
| `write.rs` | Mutating operations: settable check, write, AX read-back |
| `inventory.rs`, `events.rs`, `hover.rs` | Window inventory, AX event intake and the pointer hit-test (`HoverTracker`) |
| `outputs.rs`, `pointer.rs`, `hotkeys.rs`, `inspection.rs` | Output, pointer, hotkey and inspection facets |
| `../session.rs` (`mod tests`) | In-crate session tests |

## For AI Agents

### Working In This Directory
- Check attribute settability before every write and confirm through read-back; a delivered write is not `Applied`.
- Spaces and maximize operations report `UnsupportedReason`.
- The observed inventory is read by a worker, never by `tick`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-macos` (for example `--test macos_behavior`).

## Dependencies

### Internal
`tessera-backend`, `tessera-core`, `../client.rs`, `../error.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
