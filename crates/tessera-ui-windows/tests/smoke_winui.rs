// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 4: live Windows desktop, WinUI, UIA, HUD, and tray smoke tests (Windows only).
//!
//! Run with `cargo nextest run --profile tier4 --run-ignored only -p tessera-ui-windows --test smoke_winui`
//! and `--test-threads=1` on a Windows desktop session with the Windows App Runtime staged.
#![cfg(windows)]

mod common;
#[path = "common/witness.rs"]
mod witness;

#[path = "smoke_winui/artwork_conformance.rs"]
mod artwork_conformance;
#[path = "smoke_winui/artwork_playback.rs"]
mod artwork_playback;
#[cfg(debug_assertions)]
#[path = "smoke_winui/artwork_scale_change.rs"]
mod artwork_scale_change;

#[path = "smoke_winui/count_live.rs"]
mod count_live;
#[path = "smoke_winui/held_order_keys.rs"]
mod held_order_keys;
#[path = "smoke_winui/folder_chooser.rs"]
mod folder_chooser;
#[path = "smoke_winui/hud_area.rs"]
mod hud_area;

#[path = "smoke_winui/hud_card_core.rs"]
mod hud_card_core;
#[path = "smoke_winui/hud_less_motion.rs"]
mod hud_less_motion;
#[path = "smoke_winui/hud_see_through.rs"]
mod hud_see_through;
#[path = "smoke_winui/hud_spoken.rs"]
mod hud_spoken;
#[path = "smoke_winui/narrow_winui.rs"]
mod narrow_winui;
#[path = "smoke_winui/rapid_moves.rs"]
mod rapid_moves;
#[path = "smoke_winui/surface_hud_stacking.rs"]
mod surface_hud_stacking;
#[path = "smoke_winui/swap_playback.rs"]
mod swap_playback;
#[path = "smoke_winui/tray_accent_capture.rs"]
mod tray_accent_capture;
#[path = "smoke_winui/tray_explorer_restart.rs"]
mod tray_explorer_restart;
#[path = "smoke_winui/tray_mark_state.rs"]
mod tray_mark_state;
#[path = "smoke_winui/tray_tooltip_locale.rs"]
mod tray_tooltip_locale;
#[path = "smoke_winui/undo_live.rs"]
mod undo_live;
#[path = "smoke_winui/winui_about.rs"]
mod winui_about;
#[path = "smoke_winui/winui_areas_window_row.rs"]
mod winui_areas_window_row;
#[path = "smoke_winui/winui_by_keys.rs"]
mod winui_by_keys;
#[path = "smoke_winui/winui_contrast_switch.rs"]
mod winui_contrast_switch;
#[path = "smoke_winui/winui_contrast_theme.rs"]
mod winui_contrast_theme;
#[path = "smoke_winui/winui_focusable_names.rs"]
mod winui_focusable_names;
#[path = "smoke_winui/winui_headings.rs"]
mod winui_headings;
#[path = "smoke_winui/winui_layouts_main_size.rs"]
mod winui_layouts_main_size;
#[path = "smoke_winui/winui_layouts_matrix.rs"]
mod winui_layouts_matrix;
#[path = "smoke_winui/winui_layouts_press.rs"]
mod winui_layouts_press;
#[path = "smoke_winui/winui_main_pane_slider.rs"]
mod winui_main_pane_slider;
#[path = "smoke_winui/winui_mouse_link.rs"]
mod winui_mouse_link;
#[path = "smoke_winui/winui_page_names.rs"]
mod winui_page_names;
#[path = "smoke_winui/winui_page_states.rs"]
mod winui_page_states;
#[path = "smoke_winui/winui_pages_live.rs"]
mod winui_pages_live;
#[path = "smoke_winui/winui_pro_withdrawal.rs"]
mod winui_pro_withdrawal;
#[path = "smoke_winui/winui_radio_help.rs"]
mod winui_radio_help;
#[path = "smoke_winui/winui_reload_live.rs"]
mod winui_reload_live;
#[path = "smoke_winui/winui_reopen_size.rs"]
mod winui_reopen_size;
#[path = "smoke_winui/winui_reorder_live.rs"]
mod winui_reorder_live;
#[path = "smoke_winui/winui_row_gap.rs"]
mod winui_row_gap;
#[path = "smoke_winui/winui_row_lines.rs"]
mod winui_row_lines;
#[path = "smoke_winui/winui_row_ring.rs"]
mod winui_row_ring;
#[path = "smoke_winui/winui_row_wrap.rs"]
mod winui_row_wrap;
#[path = "smoke_winui/winui_rules_no_areas.rs"]
mod winui_rules_no_areas;
#[path = "smoke_winui/winui_search_keys.rs"]
mod winui_search_keys;
#[path = "smoke_winui/winui_search_messages.rs"]
mod winui_search_messages;
#[path = "smoke_winui/winui_smoke.rs"]
mod winui_smoke;

#[test]
#[ignore = "requires the interactive isolated Windows desktop"]
fn windows_monitor_rule_live() {
    let _live = common::uia::live_window();
    tessera_app_test_support::monitor_rule_live::exercise();
}

#[test]
#[ignore = "requires an interactive Windows desktop with mixed monitor scales"]
fn windows_monitor_rule_mixed_scale_live() {
    let _live = common::uia::live_window();
    tessera_app_test_support::monitor_rule_live::exercise_mixed_scale();
}
