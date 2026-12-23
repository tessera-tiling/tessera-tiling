# crates/tessera-ui/src/toolkit/factory

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the factory contract (`../factory.rs`).

## Key Files
| File | Description |
|---|---|
| `resolved.rs` | `ResolvedNode`: one node ready for a peer, with its position, options and ground |
| `equality.rs` | `PartialEq` of `ResolvedNode`: when two resolved nodes are the same for a peer |

## For AI Agents
- A new `ResolvedNode` field that a peer reads must also be compared in `equality.rs`.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_c) and test(/^toolkit_factory::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
