# crates/tessera-app-test-support/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The library sources of the application test support crate.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `pub use pretty_assertions::{assert_eq, assert_ne}` and the shared fakes |
| `harness.rs` | The shared `tessera-app` test harness, imported by a test binary as `use tessera_app_test_support::harness as common;` |
| `harness/` | Drivers, decorators, fixtures, CLI and log capture; `harness/unix/` holds the Unix and live-session helpers (X11, GNOME, UI plugins) |
| `control_walk.rs` | `walk`: drives every control of the Preferences window and names the faults; `control_walk/` holds the `Desk` it runs on, the window over the session, and what the reader can do to a control |
| `context_profiles.rs` | `FakeContextProfiles`: a `ContextProfilePort` over the core selector and a `FakeWallClock`, without a network source; a time boundary is looked at again whole minutes later |
| `mcp_listener.rs` | `FakeMcpListener`: an `McpListenerPort` that tells the session one listener state and records the calls of the loop |
| `launcher.rs` | `FakeLauncher` and `assert_launcher_contract`, the contract every `Launcher` keeps |
| `native_drag.rs` | `Rig`: the isolated fake whose system tiler places a dropped window after the release; `native_drag_rig!` gives one test statics of its own |
| `sync_folder.rs` | `FakeSyncFolder`: every machine's files in one map; `put` places another machine's file |
| `network_source.rs` | `FakeNetworkSource`: a settable `tessera_core::profiles::NetworkSource`; setting another connection stands for a platform change notification |
| `wall_clock.rs` | `FakeWallClock`: a settable `tessera_core::profiles::WallClock`; setting another local time stands for time passing or a time zone change |
| `custom_layouts.rs` | `FakeCustomLayouts`: fixed scripts; an evaluation starts and finishes only when the test answers it |
| `extension.rs` | Fake extension: doubles of the `tessera_app::Extensions` ports |
| `recording_adapter.rs` | `RecordingAdapter`: a double of the UI runtime duty traits of `tessera_ui` |
| `count_live.rs` | `count_moves_the_windows`: the number of main windows under the real pointer and keyboard of each toolkit, with one printed line for each action |
| `undo_live.rs` | `undo_moves_the_windows_back`: the live Undo scenario each toolkit runs with its own `GapPage`, over the real session (`Desk::live`) or fake windows (`Desk::fake`) |
| `test_env.rs` | Guards of the live tests, such as `assert_not_user_display` and `rerun_with_env` |
| `live_client.rs` | Windows that a live test opens for itself, one implementation for each system |
| `undo_input.rs` | Live checks on Linux of pointer hold and keyboard history |

## Subdirectories
| Directory | Purpose |
|---|---|
| `control_walk/` | Parts of the Preferences control walk (see `control_walk/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Keep helpers free of `env!("CARGO_BIN_EXE_*")` and `env!("CARGO_TARGET_TMPDIR")`: those exist only in a `tessera-app` test binary, which passes them as arguments.

### Testing Requirements
`cargo nextest run --locked -p tessera-app -p tessera-app-test-support`

## Dependencies

### External
`pretty_assertions`, `rustix`, `serde_json`, `tempfile`, `tracing`, `tracing-subscriber`, `x11rb`; `tessera-app` and the adapter and test-support crates the live helpers drive.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
