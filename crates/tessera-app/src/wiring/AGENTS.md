# crates/tessera-app/src/wiring

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Session assembly: the `App` controller that connects the neutral crates (core state, backend facets, UI facade, configuration) and executes the effects the reducer returns. `../wiring.rs` defines `App`, `UiBinding`, `Announcement`; every input from outside enters through `input.rs`.

## Key Files
| File | Description |
|---|---|
| `../wiring.rs` | `App`, `UiBinding`, `Announcement`, module wiring. |
| `input.rs` | The session's single entry point: `Input`, `Reply`, `Handled`, `ShutdownOutcome`. |
| `startup.rs` | Controller startup: application claim, session load, poll loop (`run_mode`). |
| `lifecycle.rs` | Configuration load, command application and persistence (`StartupEnv`, `OperationTraceSpec`). |
| `config_apply.rs, config_store.rs` | Project a decoded configuration onto core state; hold the file, the configuration in effect and the next write time. |
| `custom_layouts.rs` | The session side of the custom-layout port: selection, licence checks, arbitration and applying the geometry the engine returns. |
| `layout_memory.rs` | Layouts remembered per output and workspace. |
| `layout_splits.rs` | BSP splits and line weights remembered per area. |
| `layout_workspaces.rs` | Saved layouts of a workspace that appears, or changes its number, while the session runs. |
| `monitor_names.rs` | What follows when a monitor has another name, or another monitor is on a known output. |
| `layout_suggestions.rs` | Layout offered per output by its shape class: triggers, explicit-choice protection, accept, stored dismissals and the per-output report. |
| `observe.rs, events.rs` | Seed core state from a backend snapshot; drain and reconcile backend events. |
| `effects.rs, frame_conciliation.rs` | Effect execution against backend facets; frame plan and conciliator bookkeeping. |
| `preferences.rs` | Preferences change dispatch table and session rollback. |
| `pages.rs` | What the session lends the pages an extension contributes: the facts they show and the operations their changes run. |
| `session_component.rs` | `SessionComponent` and `SessionContext`: the seam for a follower that acts on a tick, a configuration change and shutdown. |
| `profiles.rs` | Context profiles: the facts the session observes, the access gate, the build's `ContextProfilePort` and the one path that applies a switch. |
| `license.rs` | The session side of the licence port: the access in force, `require`, licence reloads and the seat poll the extension follows. |
| `shortcuts.rs` | Shortcut registration with the backend and the preferences path that rewrites bindings. |
| `decorations.rs, overflow.rs, placement.rs, workspace.rs` | Window decorations policy glue, overflow handling, HUD and open-window placement, workspace assignment and return. |
| `live_settings.rs` | `apply_live_settings`: gives the HUD, the notifier and the look the time on screen, the channel, the theme and the accent in force. |
| `language.rs, tray.rs, stacking.rs, pick.rs` | Language switching, tray menu projection, HUD stacking, pick by click. |
| `diagnostics.rs, operation_trace.rs` | Observation and restore diagnostics for the Debug tab; NDJSON operation trace and latency CSV. |
| `wakeup.rs` | What the controller loop sleeps on. |
| `sync.rs` | Folder sync follower: export 5 s after a save, poll at start, on reload and every 60 s, import the newest complete snapshot, merge, apply, reload once, conflict records, incomplete-snapshot counter. Tests in `crates/tessera-pro/features/tests/licensing/wiring_sync.rs`. |
| `window_sessions.rs` | Window session restore: claims open windows, launches missing applications, sends one placement step at a time, confirms from observation, times out on the session clock and reports. |
| `placement/open_windows.rs` | The open windows the rule editors offer (`open_windows_model`) and the wording of a backend error the editors show. |
| `workspace/assignments.rs` | Assignment rules: the workspace a new window belongs to. Unit tests in `assignments/tests/rule.rs`. |
| `monitor_return.rs` | Collects the changes of the connected displays, then applies one final layout |
| `monitor_return/archive.rs` | The file that keeps the places of the windows across a restart |
| `recovery.rs` | One-off restore orders and their record across process lifetimes |
| `new_version.rs` | The daily check for a new version: consent, choice of the release and its clocks |
| `panel.rs` | The session side of the shortcut guide, and the invitation to a first arrangement |
| `problem_notices.rs` | One notice for the problems of a start |
| `session_keys.rs` | The shortcut slots of the saved sessions |
| `layout_arrangement.rs` | The saved choice between one layout for every monitor and one for each |
| `window_sessions/card.rs` | The card that shows the progress of a session restore |
| `window_sessions/windows.rs` | The open windows that a restore can claim, and the steps of each to its saved place |

## Subdirectories
| Directory | Purpose |
|---|---|
| `config_store/` | Parts of the configuration store and its unit tests (see `config_store/AGENTS.md`) |
| `decorations/` | Window-decorations policy, apply and restore (see `decorations/AGENTS.md`) |
| `diagnostics/` | Unit tests for `diagnostics.rs`: what the session could not observe or restore, kept for the Debug tab |
| `effects/` | Effect execution, conciliation and geometry feedback (see `effects/AGENTS.md`) |
| `events/` | Backend event reconciliation and drop handling (see `events/AGENTS.md`) |
| `frame_conciliation/` | Frame plan, capture, owed relayout and trace (see `frame_conciliation/AGENTS.md`) |
| `lifecycle/` | Session accessors and commands (see `lifecycle/AGENTS.md`) |
| `observe/` | Snapshot translation, outputs and windows (see `observe/AGENTS.md`) |
| `placement/` | Open-windows listing of `placement.rs` |
| `preferences/` | Preferences change handlers and the model snapshot (see `preferences/AGENTS.md`) |
| `shortcuts/` | Unit tests for `shortcuts.rs`, the registration of shortcut bindings with the backend |
| `sync/` | The parts of the folder sync follower (see `sync/AGENTS.md`) |
| `layout_suggestions/`, `tray/` | Unit tests of `layout_suggestions.rs` and `tray.rs` |
| `startup/` | UI bridge, first-run autostart and startup tests (see `startup/AGENTS.md`) |
| `workspace/` | Workspace assignment rules and scheduled return |

## For AI Agents

### Working In This Directory
- The session (`App`) is `Rc<RefCell<..>>` territory and is not `Send`; other threads reach it only through queued jobs (`../control/`).
- A mutation counts as applied only when the resulting state is observed from the backend.
- Charter known deviations apply in `crates/tessera-app/src/wiring/`: overflow rule, float verdict, hide-tiled and natural-size memory, and availability matrix are to move to neutral crates; add no new policy here.
- No `std::env` reads here, and no platform `cfg` beyond the plugin broadcasts of `language.rs` and `live_settings.rs`; values come from `../platform/`. Test-only gates in unit-test files are exempt (charter, known deviations).
- Nothing on `App` is `#[doc(hidden)]`. Tests reach the session through `App::handle(Input)` (`Input::Command` carries a core command), the read accessors and the injection points whose fakes live in `tessera-app-test-support`. A test that needs a crate-private item lives inline under `src/` (`#[cfg(test)]`).
- `placement/`: HUD geometry is computed in `tessera-core`; keep only the call here. Tests: `cargo nextest run --locked -p tessera-app --test preferences ui_and_parity::` (`hud_placement`, `hud_place_wm`, `hud_window_count`); `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`open_windows_model`).
- `workspace/`: Rule sets and `workspace_ref_for` come from `tessera_core::rules`; this directory applies the verdicts through backend facets. Tests: `cargo nextest run --locked -p tessera-app --test layouts workspace_layouts::`; `cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::` (`workspace_assignment`, `workspace_return_failure`).

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib -E 'test(/^wiring::/)'` for unit tests; integration tests drive the session through `App::handle` and the `tessera_app_test_support::harness` fixtures (`cargo nextest run --locked -p tessera-app --test commands -E 'test(/^commands_dispatch::/)'`, `--test preferences -E 'test(/^preferences_flow::/)'`, `--test layouts -E 'test(/^tiling_geometry::/)'`).

## Dependencies

### Internal
`tessera_core`, `tessera_backend`, `tessera_ui`, `tessera_config`, `tessera_settings`, `tessera_i18n`, `tessera_control`, `crate::platform`, `crate::error`.

### External
`serde_json`, `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
