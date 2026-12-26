# crates/tessera-backend-bridge/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
What the GNOME and KWin extension backends share: serde wire types, one session driver implementing every facet over a `CompositorPlatform`, the paged snapshot and resync core, the mutation transport and judging, event and hotkey routing, and the wire policy both compositor scripts enforce.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list and public re-exports, including `gate` |
| `kernel_edid.rs` | The EDID of a port from `/sys/class/drm`, read only when one connected port fits |
| `wire.rs` | Shared wire types, `OperationReply`, `WireRect` conversions |
| `preapply.rs` | Known deviation (the rule belongs in `tessera-backend`): refuses or clamps a geometry request from the last snapshot before it is sent |
| `driver.rs` | `BridgeSessionDriver` and its `SessionDriver` implementation; the rest is in `driver/` |
| `session.rs` | `BridgeSessionCore`, `CompositorBridgeClient`: paged snapshot (`MAX_WINDOWS_PER_PAGE`), epoch mapping, `ResyncTracker` gating, `SnapshotCache` reuse |
| `transport.rs` | Mutation transport, reply-judging strategies, the mutation facets on `BridgeSessionCore` |
| `bridge.rs` | Faults, limits and paging shared by the bridges (`IpcFault`) |
| `events.rs` | Event routing and hotkey-trigger translation |
| `hotkeys.rs` | Generation-scoped hotkey booking |
| `policy.rs` | `ExtensionPolicy`: the wire policy Rust owns, with its two renderers |
| `prelude.rs`, `prelude.js` | The DTO helpers both compositor scripts share (state facts, size-limit sentinel), as a plain script or an ES module |
| `window_type.rs` | `WireWindowType` and its mapping to `tessera-core` |
| `driver/platform.rs` | The `CompositorPlatform` trait: the bridge client, declared operations, clock, outputs, workspaces, hotkeys and picker |
| `driver/facets.rs` | The backend facet traits implemented once for `BridgeSessionDriver<P>` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `driver/` | Parts of the shared `BridgeSessionDriver`: what a compositor supplies, and the facet implementations. The driver itself is in `driver.rs` |

## For AI Agents

### Working In This Directory
- No I/O except files that the Linux kernel publishes under `/proc` and `/sys`, no `BackendFactory`, no compositor calls; a compositor difference becomes an associated item of `CompositorPlatform`, never a branch on a name.
- Every wire struct and enum denies unknown fields.
- A value both scripts enforce goes in `policy.rs`; both scripts get it by rendering, never by hand.
- `driver.rs` names `unix` and `target_os = "linux"`, as the charter records.
- `driver/`: A compositor difference goes in an item of `CompositorPlatform`, never a branch on a name.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-bridge`

### Common Patterns
Generic driver over a platform trait; exact JSON bytes asserted for each wire type.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`getrandom`, `serde`, `serde_json`, `strum`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
