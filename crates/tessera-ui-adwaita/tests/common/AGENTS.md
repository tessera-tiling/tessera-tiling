# crates/tessera-ui-adwaita/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Shared fixtures for Adwaita integration-test binaries. It is included with `#[path]` by `tests/preferences/main.rs`, not a test target.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | `default_layout_cycle()`: the core's built-in layout cycle (`LayoutId::DEFAULT_CYCLE`). |

## For AI Agents

### Working In This Directory
Keep only fixtures several targets share; a helper used by one target goes in that target.

### Testing Requirements
No target of its own; exercised through `cargo nextest run --locked -p tessera-ui-adwaita --test preferences`.

## Dependencies

### Internal
`tessera-core::layout`.


## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
