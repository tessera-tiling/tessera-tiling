# crates/tessera-ui-iced/src/a11y

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Accessibility of the pane windows; the pure tree builder is `../a11y.rs`.

## Key Files
| File | Description |
|---|---|
| `adapter.rs` | Serves each pane tree over AT-SPI, UI Automation or NSAccessibility, on the event-loop thread. |
| `tests.rs` | Tests of the tree roles, ids and actions. |

## For AI Agents
- The macOS adapter needs `unsafe` with a valid `NSView`, on the main thread.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
