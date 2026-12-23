# crates/tessera-backend-x11/tests/smoke_x11

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Modules of the live `smoke_x11` target; `live_pick*.rs` belong to `smoke_x11_pick`. All need a real X server, and all but `reread_contract.rs` need xfwm4.

## Key Files
| File | Description |
|---|---|
| `xfwm4_semantic_contract.rs`, `xfwm4_factory_live.rs`, `live_observation.rs` | Check the shared semantic contract, the production factory and observation. |
| `geometry_and_window_state_contract.rs`, `frame_request_settle.rs`, `fullscreen_live.rs`, `unmaximize_live.rs`, `window_above_live.rs`, `hud_background_live.rs` | Check frame requests and window state. |
| `focus_and_warp_contract.rs`, `pointer_queries.rs`, `ewmh_workspace_and_sticky_contract.rs` | Check focus, pointer warp and queries, workspaces and sticky windows. |
| `hotkeys_contract.rs`, `keymap_reregistration_contract.rs`, `keyboard_layout_events.rs`, `live_hotkey_collision.rs` | Check global hotkeys, collisions and keymap changes. |
| `decorations_contract.rs`, `live_decorations.rs`, `live_decorations_refusals.rs`, `decorations_fixture.rs` | Check hide, restore and refusal of decorations; the fixture holds the shared window and helpers. |
| `live_randr_monitors.rs`, `randr_multi_output_and_work_area_contract.rs`, `randr_dummy_geometry.rs`, `randr_dummy_refusal_contract.rs` | Check outputs and work areas; all but `live_randr_monitors.rs` need the `x11-dummy` live session. |
| `operation_trace_live.rs`, `reread_contract.rs`, `inspection_and_redaction_contract.rs`, `debug_inspection_live.rs` | Check operation traces, read-back confirmation, inspection and title redaction. `reread_contract.rs` needs the `x11-bare` live session, which has no window manager. |
| `read_cache_live.rs`, `root_reads.rs`, `wake_fd_live.rs`, `x11_event_wake.rs` | Check the read cache, the root reads of an idle tick and event loop wakeups. |
| `live_pick.rs`, `live_pick_keyboard.rs` | Check the pick by click and that only Escape is intercepted during a pick. |
| `wait.rs` | Observes until a condition holds or the deadline passes; `../common/mod.rs` declares it. |

## For AI Agents

### Working In This Directory
Add a new module to `../smoke_x11.rs`. Never run these on the user's display, and never wait a fixed time for xfwm4.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 --run-ignored only` inside the `x11` live session; use `--test smoke_x11_pick` for the pick files.

## Manual Notes
