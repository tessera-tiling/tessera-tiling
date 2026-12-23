# crates/tessera-ui-macos/src/peers/place

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The parts of `../place.rs`, which places a peer among its siblings in the parent's slot.

## Key Files
| File | Description |
|---|---|
| `fit.rs` | How a placed child fits its stack: height in a row, insets and margin, stretch and share of the extent. |
| `slots.rs` | Where a child stands in a slot: description column of a titled row, button line, stack of a slot, unit line, radio column and recorder row. |
| `tests.rs` | Test that a one-third fraction and a fill child split a horizontal stack one to two. |

## For AI Agents

Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. Sizes and order come from the node.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
