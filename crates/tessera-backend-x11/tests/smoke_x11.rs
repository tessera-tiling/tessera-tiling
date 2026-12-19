// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the X11/xfwm4 adapter against a real X display and window manager of the `x11` live
//! session. `smoke_x11_wm_restart` replaces the window manager and stays its own binary.

mod common;
#[path = "smoke_x11/decorations_fixture.rs"]
mod decorations_fixture;

#[path = "smoke_x11/debug_inspection_live.rs"]
mod debug_inspection_live;
#[path = "smoke_x11/decorations_contract.rs"]
mod decorations_contract;
#[path = "smoke_x11/ewmh_workspace_and_sticky_contract.rs"]
mod ewmh_workspace_and_sticky_contract;
#[path = "smoke_x11/focus_and_warp_contract.rs"]
mod focus_and_warp_contract;
#[path = "smoke_x11/frame_request_settle.rs"]
mod frame_request_settle;
#[path = "smoke_x11/fullscreen_live.rs"]
mod fullscreen_live;
#[path = "smoke_x11/geometry_and_window_state_contract.rs"]
mod geometry_and_window_state_contract;
#[path = "smoke_x11/hotkeys_contract.rs"]
mod hotkeys_contract;
#[path = "smoke_x11/hud_background_live.rs"]
mod hud_background_live;
#[path = "smoke_x11/inspection_and_redaction_contract.rs"]
mod inspection_and_redaction_contract;
#[path = "smoke_x11/keyboard_layout_events.rs"]
mod keyboard_layout_events;
#[path = "smoke_x11/keymap_reregistration_contract.rs"]
mod keymap_reregistration_contract;
#[path = "smoke_x11/live_decorations.rs"]
mod live_decorations;
#[path = "smoke_x11/live_decorations_refusals.rs"]
mod live_decorations_refusals;
#[path = "smoke_x11/live_hotkey_collision.rs"]
mod live_hotkey_collision;
#[path = "smoke_x11/live_observation.rs"]
mod live_observation;
#[path = "smoke_x11/live_randr_monitors.rs"]
mod live_randr_monitors;
#[path = "smoke_x11/operation_trace_live.rs"]
mod operation_trace_live;
#[path = "smoke_x11/pointer_queries.rs"]
mod pointer_queries;
#[path = "smoke_x11/randr_dummy_geometry.rs"]
mod randr_dummy_geometry;
#[path = "smoke_x11/randr_dummy_refusal_contract.rs"]
mod randr_dummy_refusal_contract;
#[path = "smoke_x11/randr_multi_output_and_work_area_contract.rs"]
mod randr_multi_output_and_work_area_contract;
#[path = "smoke_x11/read_cache_live.rs"]
mod read_cache_live;
#[path = "smoke_x11/reread_contract.rs"]
mod reread_contract;
#[path = "smoke_x11/root_reads.rs"]
mod root_reads;
#[path = "smoke_x11/unmaximize_live.rs"]
mod unmaximize_live;
#[path = "smoke_x11/wake_fd_live.rs"]
mod wake_fd_live;
#[path = "smoke_x11/window_above_live.rs"]
mod window_above_live;
#[path = "smoke_x11/x11_event_wake.rs"]
mod x11_event_wake;
#[path = "smoke_x11/xfwm4_factory_live.rs"]
mod xfwm4_factory_live;
#[path = "smoke_x11/xfwm4_semantic_contract.rs"]
mod xfwm4_semantic_contract;
