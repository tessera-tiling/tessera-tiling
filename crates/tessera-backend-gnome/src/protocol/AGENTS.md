# crates/tessera-backend-gnome/src/protocol

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the wire protocol beside `../protocol.rs`: pushed events and the extension policy.

## Key Files
| File | Description |
|---|---|
| `events.rs` | `GnomeEvent`: the events the extension pushes, with the sequence number and effect of each |
| `policy.rs` | The operations, limits and window types the Shell extension is generated with (`extension_policy`, `extension_policy_module`) |

## For AI Agents

### Working In This Directory
`../../extension/policy.js` is generated from this policy; do not edit that block by hand. The `js_ops` tests keep the two equal.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test gnome_behavior --run-ignored only js_` (needs `node`).

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-bridge`, `tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
