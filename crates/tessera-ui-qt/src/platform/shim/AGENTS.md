# crates/tessera-ui-qt/src/platform/shim

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Parts of the C++ shim's Rust side: the appearance a person chose, and the test driver.

## Key Files
| File | Description |
|---|---|
| `probe.rs` | Reads, drives and renders the QML the provider loads; built only with the `probe` feature |
| `scheme.rs` | `apply_scheme`: puts light, dark or the system's appearance in force, with the core's colours where the desktop has none |

## For AI Agents

### Working In This Directory
`probe.rs` is compiled only under the `probe` feature, which the crate's own tests enable, so the shipped plugin carries none of it. It pairs with `cpp/shim_probe.cpp`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`

## Dependencies

### Internal
`../shim.rs`, `cpp/shim_probe.cpp`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
