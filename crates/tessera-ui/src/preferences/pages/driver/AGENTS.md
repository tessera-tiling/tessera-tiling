# crates/tessera-ui/src/preferences/pages/driver

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the page driver (`../driver.rs`).

## Key Files
| File | Description |
|---|---|
| `page_driver.rs` | `PageDriver`: realizes the page tree through a `ToolkitFactory` and applies its effects (`apply_effects`); the `PageRenderer` contract |
| `page_impls.rs` | The `PreferencesPage` implementation of each page state |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_a) and test(/^page_driver_sync::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
