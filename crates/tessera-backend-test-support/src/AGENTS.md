# crates/tessera-backend-test-support/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Library root of the backend test support: clock, live-session guard, native-test runner and the contract suite.

## Key Files
| File | Description |
|---|---|
| `pointer.rs`, `ei_input.py` | `Pointer` and `Keyboard`: input devices driven through KWin's EIS endpoint (libei) for the live KDE tests |
| `lib.rs` | Declares `clock`, `contract`, `fake_backend`, `inspection`, `live_session`, `own_windows`, `pick`, `pointer`, `query_hook`, `runner`, `kwin_settings` (Linux), `windows_live` (Windows) |
| `clock.rs` | `FakeClock` |
| `live_session.rs` | Tier 4 guards: `unrun_line`, `skip`, `require_profile`, `unrun`, `tool_listed`, `tool_required` |
| `runner.rs` | `Selection`, `run_cases` for `harness = false` binaries, and `named_case` for those that start nothing without the name of a case |
| `contract.rs` | Root of the contract suite: `ContractFixture`, `ContractCase`, `violations` (parts in `contract/`) |
| `fake_backend.rs` | Scripted and capability-varied fake backend factories for application wiring tests |
| `inspection.rs` | `FailingInspectionFacet`: an inspection facet that fails every read |
| `own_windows.rs` | `OwnWindows`: windows a live test (macOS, Windows or Linux) opens for itself, so it uses no application of the user; `beside_a_person` and `tiles_only_titles`: the settings of its session, which leave the windows and the shortcuts of the user alone |
| `pick.rs` | `picks`: the pick events a session reports |
| `query_hook.rs` | `QueryHook`: injected delay, failure, panic and call counting for query ports |
| `kwin_settings.rs` | Serializes changes to the script switch of the live KWin profile across test binaries (Linux) |
| `windows_live.rs` | Desktop observations that the Windows integration tests share; `windows_live/dialog.rs` answers a modal dialog from a second thread and closes it |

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
`pretty_assertions`, `serde_json`, `strum`, `thiserror`, and `windows` on Windows.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
