# crates/tessera-ui-macos/src/preferences/window/imp/build

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The parts of `../build.rs`, which builds the pages and the window controls.

## Key Files
| File | Description |
|---|---|
| `header.rs` | The organization header of a page: its parts, the compact picker, where the head goes and the organization state. |
| `sidebar.rs` | The sidebar of the window: its width, the selected row and the column it sizes. |

## For AI Agents

Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
