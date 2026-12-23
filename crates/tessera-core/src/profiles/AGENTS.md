# crates/tessera-core/src/profiles

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Submodules of `profiles.rs`: which context profile applies, and when to check again.

## Key Files
| File | Description |
|---|---|
| `select.rs` | Context facts, the `NetworkSource` port, condition evaluation (unknown is false) and the pure `select` with precedence and settle times. |
| `clock.rs` | The `WallClock` port and `next_change_after` for `time` conditions. |

## For AI Agents
- Time and network state come through ports or parameters.
- Tests: `cargo nextest run --locked -p tessera-core --test profiles` (`../../tests/profiles.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
