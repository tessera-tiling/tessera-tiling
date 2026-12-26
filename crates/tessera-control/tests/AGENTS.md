# crates/tessera-control/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Integration tests of the control contract.

## Key Files
| File | Description |
|---|---|
| `port_contract.rs` | Session views: no window title field, hostile class names cleaned and cut, state summary per monitor |
| `peer.rs` | The local socket peer check accepts the same uid and refuses another |

## For AI Agents

### Working In This Directory
- Keep title-free views covered when a view gains a field.

### Testing Requirements
`cargo nextest run --locked -p tessera-control`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
