# crates/tessera-app/src/runtime/poller

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the controller tick in `../poller.rs`.

## Key Files
| File | Description |
|---|---|
| `tick.rs` | One poll tick (`TickState`): what the loop drains, applies and reports each time it wakes. |
| `tests.rs` | Unit tests of which UI actions a reload or a session change runs. |

## For AI Agents

### Working In This Directory
- Add no new policy here; `../poller.rs` already holds a known deviation of the crate charter.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib runtime::poller`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
