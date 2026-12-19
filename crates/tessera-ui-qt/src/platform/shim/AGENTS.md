# crates/tessera-ui-qt/src/platform/shim

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The test driver of the C++ shim.

## Key Files
| File | Description |
|---|---|
| `probe.rs` | Reads, drives and renders the QML the provider loads; built only with the `probe` feature |

## For AI Agents

### Working In This Directory
Compiled only under the `probe` feature, which the crate's own tests enable, so the shipped plugin carries none of it. Pairs with `cpp/shim_probe.cpp`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`

## Dependencies

### Internal
`../shim.rs`, `cpp/shim_probe.cpp`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
