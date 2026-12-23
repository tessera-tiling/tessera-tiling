# crates/tessera-ui-macos/src/preferences/widgets/controls

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The parts of `../controls.rs`, the controls wired to Rust closures.

## Key Files
| File | Description |
|---|---|
| `field.rs` | Text fields: `SearchKeys`, the `PrefsFieldDelegate` that reports edits and commands, and `Wired`, which keeps a target next to its view. |
| `popup.rs` | Pop-up buttons: adding and filling items, the pop-up itself, its fitted width and the selected index. |

## For AI Agents

Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
