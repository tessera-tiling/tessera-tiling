# crates/tessera-backend-bridge/src/driver

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the shared `BridgeSessionDriver`: what a compositor supplies, and the facet implementations. The driver itself is in `../driver.rs`.

## Key Files
| File | Description |
|---|---|
| `platform.rs` | The `CompositorPlatform` trait: the bridge client, declared operations, clock, outputs, workspaces, hotkeys and picker |
| `facets.rs` | The backend facet traits implemented once for `BridgeSessionDriver<P>` |

## For AI Agents

### Working In This Directory
- A compositor difference goes in an item of `CompositorPlatform`, never a branch on a name.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-bridge`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
