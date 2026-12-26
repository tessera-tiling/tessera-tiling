# crates/tessera-ui-macos/src/peers/apply

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The parts of `../apply.rs`, which brings a peer's native object to the state a node declares.

## Key Files
| File | Description |
|---|---|
| `controls.rs` | Applies the state of a control: pictures, pop-up items, the recorder, chips and row fills. |
| `look.rs` | Applies the drawn look: toast pill, banner band, text ink and fonts, card frame and key equivalent. |
| `names.rs` | Applies what a screen reader is told of a node: name, selection and help. |
| `text.rs` | Applies the text of a node: ink, lines, refusal, number parts, weight and wrap. |

## For AI Agents

Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. A peer takes its state from the node; it writes no default.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
