# crates/tessera-ui-macos/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `src_units` test target: behaviour of the crate's modules through its public API, split out of `src/`.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules below. |
| `crate_root.rs` | Runtime adapter behaviour: wake registration, timers, activation, preferences actions and typed failures, also off macOS. |
| `hud.rs` | Pixels of the notice thumbnail and the HUD accent follow the plan of the core and the live system accent. |
| `shortcuts.rs` | Key grammar of the Shortcuts recorder: GTK syntax, rejected keys and reserved main-menu combinations. |

## For AI Agents

Use only the public API of the crate. Run with `cargo nextest run --locked -p tessera-ui-macos --test src_units`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
