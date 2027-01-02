# crates/tessera-ui-linux-test-support/src/adwaita

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
What tests need to run with the libadwaita look.

## Key Files
| File | Description |
|---|---|
| `libadwaita_unrun.rs` | `libadwaita_or_unrun`, the guard of a test that needs the libadwaita library. |
| `probe.rs` | `AdwProbe`, the libadwaita widget types that the shared GTK walkers ask a look about. |
| `suite.rs` | What the widget suites expect of the libadwaita look, read from `TESSERA_EXPECT_LIBADWAITA`, and the look they run with. |

## For AI Agents
These are helpers, not a test target. Run the tests of the crate that imports them with `cargo nextest run --locked -p <crate>`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
