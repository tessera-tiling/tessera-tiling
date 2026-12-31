# crates/tessera-app-test-support/src/harness

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Modules of the shared `tessera-app` test harness in `../harness.rs`: a fake window manager backend and the sessions over it.

## Key Files
| File | Description |
|---|---|
| `builders.rs` | Builders for the values the tests give the session |
| `cli.rs` | Runs the built `tessera` binary with configuration and language redirected to a temporary folder |
| `clock.rs` | `ManualClock`, which moves only when the test advances it |
| `decorated.rs` | `Decorated`: a session driver that forwards every call except those a test overrides |
| `driver.rs` | The fake window manager backend; its global hotkey facets are in `driver/hotkeys.rs`, its output and pointer facets in `driver/outputs.rs`, its tests in `driver/tests.rs` |
| `driver_decorators.rs` | `FailingDriver`: turns chosen reads into errors or removes capabilities |
| `factory.rs` | Factories that open the fake backend and the operations they declare |
| `faults.rs` | `Faults` a test switches on: failures, refusals and hidden facets |
| `fixture.rs` | `Fixture`: a session over the fake backend and the inputs a test gives it |
| `geometry_helpers.rs` | Reads the fake backend log and the last reconciliation |
| `hud_surface.rs` | `RecordingSurface`: a HUD surface double |
| `ids.rs` | The fake output identities the tests name |
| `log_capture.rs` | In-memory log sink that a test can read |
| `mouse.rs` | Inventory and placement log for the pointer move and resize suites |
| `notification.rs` | Notification strategies (`Recorder`, `Silent`) for hand-wired notifiers |
| `running.rs` | `Running`: a session that a test keeps running |
| `session.rs` | Sessions over the fake backends of the support crate |
| `shared.rs` | `Shared`: what the fake backend observed and reports next |
| `static_driver.rs` | `StaticDriver`: a fake backend whose inventory is a closure |
| `ui_runtime.rs` | Fake UI runtimes that record what the application registers |
| `unix.rs` | Helpers that name Unix types and the live-session drivers |

## Subdirectories
| Directory | Purpose |
|---|---|
| `driver/` | `hotkeys.rs`, `outputs.rs` and `tests.rs` of the fake backend (no AGENTS.md) |
| `unix/` | Unix and live-session helpers (see `unix/AGENTS.md`) |

## For AI Agents
- Declare a new module in `../harness.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
