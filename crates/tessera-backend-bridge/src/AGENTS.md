# crates/tessera-backend-bridge/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
What the GNOME and KWin extension backends share: serde wire types, one session driver implementing every facet over a `CompositorPlatform`, the paged snapshot and resync core, the mutation transport and judging, event and hotkey routing, and the wire policy both compositor scripts enforce.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Shared wire types, `OperationReply`, `gate`, `WireRect` conversions, re-exports |
| `driver.rs` | `BridgeSessionDriver`, `CompositorPlatform`, facet implementations |
| `session.rs` | `BridgeSessionCore`, `CompositorBridgeClient`: paged snapshot (`MAX_WINDOWS_PER_PAGE`), epoch mapping, `ResyncTracker` gating, `SnapshotCache` reuse |
| `transport.rs` | Mutation transport, reply-judging strategies, the mutation facets on `BridgeSessionCore` |
| `bridge.rs` | Faults, limits and paging shared by the bridges (`IpcFault`) |
| `events.rs` | Event routing and hotkey-trigger translation |
| `hotkeys.rs` | Generation-scoped hotkey booking |
| `policy.rs` | `ExtensionPolicy`: the wire policy Rust owns, with its two renderers |
| `prelude.rs`, `prelude.js` | The DTO helpers both compositor scripts share (state facts, size-limit sentinel), as a plain script or an ES module |
| `window_type.rs` | `WireWindowType` and its mapping to `tessera-core` |

## For AI Agents

### Working In This Directory
- No I/O, no `BackendFactory`, no compositor calls; a compositor difference becomes an associated item of `CompositorPlatform`, never a branch on a name.
- Every wire struct and enum denies unknown fields.
- A value both scripts enforce goes in `policy.rs`; both scripts get it by rendering, never by hand.
- `driver.rs` names `unix` and `target_os = "linux"`, as the charter records.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-bridge`

### Common Patterns
Generic driver over a platform trait; exact JSON bytes asserted for each wire type.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`serde`, `serde_json`, `strum`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
