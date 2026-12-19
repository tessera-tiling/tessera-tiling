# crates/tessera-backend-test-support/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Library root of the backend test support: clock, live-session guard, native-test runner and the contract suite.

## Key Files
| File | Description |
|---|---|
| `pointer.rs`, `ei_pointer.py` | `Pointer`: a pointer moved through KWin's EIS endpoint (libei) for the live KDE tests |
| `lib.rs` | Declares `clock`, `contract`, `live_session`, `query_hook`, `runner` |
| `clock.rs` | `FakeClock` |
| `live_session.rs` | Tier 4 guards: `unrun_line`, `skip`, `require_profile`, `unrun`, `tool_listed`, `tool_required` |
| `runner.rs` | `Selection`, `run_cases` for `harness = false` binaries |

## Subdirectories
| Directory | Purpose |
|---|---|
| `contract/` | The shared semantic contract suite (see `contract/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Advance `FakeClock` by hand; tests never sleep. Live tests are `#[ignore]`d and run only under the live-session harness.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --all-targets` (consumer of this crate).

## Dependencies

### Internal
`tessera-backend`, `tessera-core`.

### External
`pretty_assertions`, `strum`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
