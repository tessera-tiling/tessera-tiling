# crates/tessera-ui-linux-test-support/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Live HUD scenarios on a real X server. `../hud.rs` declares them as ignored tests of the importing crate.

## Key Files
| File | Description |
|---|---|
| `child.rs` | Helpers for tests that run themselves again as a child process. |
| `hud_card_capture.rs` | Captures the HUD card with the compositor off and on: solid square without it, translucent and rounded with it. |
| `hud_first_frame.rs` | Checks that the first frame of the HUD is never a black rectangle and, without a compositor, never an empty card. |

## For AI Agents
The tests are `#[ignore]`: they run only under a live session, with `cargo nextest run --locked -p <crate> --run-ignored only`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
