# crates/tessera-core/src/saved_session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Submodules of `saved_session.rs`: restore of a saved window session.

## Key Files
| File | Description |
|---|---|
| `matcher.rs` | `match_windows`: pairs saved entries with open windows. |
| `planner.rs` | `plan_entry`: the `PlacementStep`s that bring one window to its saved placement. |
| `launcher.rs` | The `Launcher` port that starts a missing application, and `UnsupportedLauncher`. |
| `run.rs` | `RestoreRun`: entries that wait, windows being placed and the deadlines. |

## For AI Agents
- Time enters as the duration since the restore started; the caller owns the clock.
- Tests: `cargo nextest run --locked -p tessera-core --test core_behavior` (`saved_session`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
