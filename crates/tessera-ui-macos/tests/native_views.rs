// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit view tests, run one after another on the process main thread (`harness = false`:
//! the views only exist there, which libtest never gives a test). Each case is a module that
//! opens its windows, checks them and closes them; a failing case fails the run and the rest still run.
//! Needs a logged-in macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
#[path = "common/mod.rs"]
mod common;

#[cfg(target_os = "macos")]
#[path = "common/new_pages.rs"]
mod new_pages;

#[cfg(target_os = "macos")]
#[path = "common/narrow_form.rs"]
mod narrow_form;

#[cfg(target_os = "macos")]
#[path = "common/sheet_windows.rs"]
mod sheet_windows;

#[cfg(target_os = "macos")]
#[path = "factory/pages.rs"]
mod pages;

#[cfg(target_os = "macos")]
#[path = "window/accent_well_click.rs"]
mod accent_well_click;

#[cfg(target_os = "macos")]
#[path = "a11y/keyed_edits.rs"]
mod keyed_edits;

#[cfg(target_os = "macos")]
#[path = "areas/areas_card_alignment.rs"]
mod areas_card_alignment;
#[cfg(target_os = "macos")]
#[path = "areas/areas_floating_tag.rs"]
mod areas_floating_tag;
#[cfg(target_os = "macos")]
#[path = "areas/areas_live_refresh.rs"]
mod areas_live_refresh;
#[cfg(target_os = "macos")]
#[path = "areas/areas_picture_size.rs"]
mod areas_picture_size;
#[cfg(target_os = "macos")]
#[path = "areas/areas_portrait_picture.rs"]
mod areas_portrait_picture;
#[cfg(target_os = "macos")]
#[path = "areas/areas_resolution_refresh.rs"]
mod areas_resolution_refresh;

#[cfg(target_os = "macos")]
#[path = "areas/monitor_cards_narrow.rs"]
mod monitor_cards_narrow;

#[cfg(target_os = "macos")]
#[path = "appearance/chip_fill_appearance.rs"]
mod chip_fill_appearance;

#[cfg(target_os = "macos")]
#[path = "appearance/control_widths.rs"]
mod control_widths;

#[cfg(target_os = "macos")]
#[path = "appkit/swap_playback.rs"]
mod swap_playback;

#[cfg(target_os = "macos")]
#[path = "appearance/artwork_pixels.rs"]
mod artwork_pixels;

#[cfg(target_os = "macos")]
#[path = "appearance/push_button_ink.rs"]
mod push_button_ink;

#[cfg(target_os = "macos")]
#[path = "appearance/chip_radius_and_tag_ink.rs"]
mod chip_radius_and_tag_ink;

#[cfg(target_os = "macos")]
#[path = "pages/chips_wrap.rs"]
mod chips_wrap;

#[cfg(target_os = "macos")]
#[path = "pages/choice_width_from_core.rs"]
mod choice_width_from_core;

#[cfg(target_os = "macos")]
#[path = "a11y/decorative_images_ax.rs"]
mod decorative_images_ax;

#[cfg(target_os = "macos")]
#[path = "window/dock_while_prefs.rs"]
mod dock_while_prefs;

#[cfg(target_os = "macos")]
#[path = "window/welcome_in_view.rs"]
mod welcome_in_view;

#[cfg(target_os = "macos")]
#[path = "escape/preferences_escape.rs"]
mod escape;

#[cfg(target_os = "macos")]
#[path = "a11y/focus_ring_contrast.rs"]
mod focus_ring_contrast;
#[cfg(target_os = "macos")]
#[path = "a11y/list_row_focus_ring.rs"]
mod list_row_focus_ring;

#[cfg(target_os = "macos")]
#[path = "pages/contributed_page.rs"]
mod contributed_page;

#[cfg(target_os = "macos")]
#[path = "pages/fold_header_from_core.rs"]
mod fold_header_from_core;

#[cfg(target_os = "macos")]
#[path = "window/header_unreadable_refresh.rs"]
mod header_unreadable_refresh;

#[cfg(target_os = "macos")]
#[path = "a11y/headings_ax.rs"]
mod headings_ax;

#[cfg(target_os = "macos")]
#[path = "hud/card_badge.rs"]
mod card_badge;
#[cfg(target_os = "macos")]
#[path = "common/guide_picture.rs"]
mod guide_picture;

#[cfg(target_os = "macos")]
#[path = "hud/guide.rs"]
mod guide;
#[cfg(target_os = "macos")]
#[path = "hud/hud_card_native.rs"]
mod hud_card_native;
#[cfg(target_os = "macos")]
#[path = "hud/mac_hud.rs"]
mod mac_hud;

#[cfg(target_os = "macos")]
#[path = "hud/notice_channels.rs"]
mod notice_channels;

#[cfg(target_os = "macos")]
#[path = "hud/hud_icon_unbundled.rs"]
mod hud_icon_unbundled;

#[cfg(target_os = "macos")]
#[path = "hud/hud_notice_lifecycle.rs"]
mod hud_notice_lifecycle;
#[cfg(target_os = "macos")]
#[path = "hud/hud_notice_title.rs"]
mod hud_notice_title;
#[cfg(target_os = "macos")]
#[path = "hud/status_signs.rs"]
mod status_signs;

#[cfg(target_os = "macos")]
#[path = "hud/new_version_capture.rs"]
mod new_version_capture;

#[cfg(target_os = "macos")]
#[path = "window/invisible_windows.rs"]
mod invisible_windows;

#[cfg(target_os = "macos")]
#[path = "layouts/layouts_cycle_drag.rs"]
mod layouts_cycle_drag;
#[cfg(target_os = "macos")]
#[path = "layouts/layouts_cycle_row_cjk.rs"]
mod layouts_cycle_row_cjk;

#[cfg(target_os = "macos")]
#[path = "layouts/layouts_cycle_row_columns.rs"]
mod layouts_cycle_row_columns;

#[cfg(target_os = "macos")]
#[path = "layouts/count_live.rs"]
mod count_live;
#[cfg(target_os = "macos")]
#[path = "layouts/layouts_detail_click.rs"]
mod layouts_detail_click;
#[cfg(target_os = "macos")]
#[path = "layouts/layouts_detail_press.rs"]
mod layouts_detail_press;

#[cfg(target_os = "macos")]
#[path = "layouts/main_pane_slider.rs"]
mod main_pane_slider;

#[cfg(target_os = "macos")]
#[path = "layouts/layouts_frames_solve.rs"]
mod layouts_frames_solve;

#[cfg(target_os = "macos")]
#[path = "layouts/layouts_matrix_popups.rs"]
mod layouts_matrix_popups;

#[cfg(target_os = "macos")]
#[path = "status_item/menu_accelerator.rs"]
mod menu_accelerator;

#[cfg(target_os = "macos")]
#[path = "status_item/main_menu_about.rs"]
mod main_menu_about;

#[cfg(target_os = "macos")]
#[path = "status_item/menubar_parity.rs"]
mod menubar_parity;

#[cfg(target_os = "macos")]
#[path = "appearance/mouse_diagram_color.rs"]
mod mouse_diagram_color;

#[cfg(target_os = "macos")]
#[path = "status_item/native_failure_text.rs"]
mod native_failure_text;

#[cfg(target_os = "macos")]
#[path = "notices/notices.rs"]
mod notices;

#[cfg(target_os = "macos")]
#[path = "factory/peer_factory.rs"]
mod peer_factory;

#[cfg(target_os = "macos")]
#[path = "factory/peer_factory_controls.rs"]
mod peer_factory_controls;

#[cfg(target_os = "macos")]
#[path = "factory/peer_factory_layout.rs"]
mod peer_factory_layout;

#[cfg(target_os = "macos")]
#[path = "factory/peer_factory_rows.rs"]
mod peer_factory_rows;

#[cfg(target_os = "macos")]
#[path = "factory/peer_factory_shell.rs"]
mod peer_factory_shell;

#[cfg(target_os = "macos")]
#[path = "permission/permission_page.rs"]
mod permission;

#[cfg(target_os = "macos")]
#[path = "a11y/permission_description_fits.rs"]
mod permission_description_fits;

#[cfg(target_os = "macos")]
#[path = "permission/missing_box_space.rs"]
mod missing_box_space;

#[cfg(target_os = "macos")]
#[path = "a11y/permission_pill_announces.rs"]
mod permission_pill_announces;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_about_parity.rs"]
mod preferences_about_parity;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_areas_parity.rs"]
mod preferences_areas_parity;

#[cfg(target_os = "macos")]
#[path = "dialogs/preferences_dialogs.rs"]
mod preferences_dialogs;
#[cfg(target_os = "macos")]
#[path = "dialogs/sync_folder_panel.rs"]
mod sync_folder_panel;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_layouts_parity.rs"]
mod preferences_layouts_parity;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_mouse_parity.rs"]
mod preferences_mouse_parity;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_areas.rs"]
mod preferences_narrow_areas;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_form.rs"]
mod preferences_narrow_form;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_german.rs"]
mod preferences_narrow_german;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_mouse.rs"]
mod preferences_narrow_mouse;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_rules.rs"]
mod preferences_narrow_rules;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_shortcuts.rs"]
mod preferences_narrow_shortcuts;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_spacing.rs"]
mod preferences_narrow_spacing;

#[cfg(target_os = "macos")]
#[path = "narrow/preferences_narrow_wide.rs"]
mod preferences_narrow_wide;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_new_pages.rs"]
mod preferences_new_pages;

#[cfg(target_os = "macos")]
#[path = "pages/every_language_fits.rs"]
mod every_language_fits;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_about.rs"]
mod preferences_pages_about;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_application.rs"]
mod preferences_pages_application;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_areas.rs"]
mod preferences_pages_areas;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_layouts.rs"]
mod preferences_pages_layouts;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_mouse.rs"]
mod preferences_pages_mouse;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_rules.rs"]
mod preferences_pages_rules;

#[cfg(target_os = "macos")]
#[path = "pages/fit_measures_what_is_asked.rs"]
mod fit_measures_what_is_asked;
#[cfg(all(target_os = "macos", debug_assertions))]
#[path = "pages/page_mounts_at_its_width.rs"]
mod page_mounts_at_its_width;
#[cfg(all(target_os = "macos", debug_assertions))]
#[path = "pages/page_opens_at_its_width.rs"]
mod page_opens_at_its_width;
#[cfg(all(target_os = "macos", debug_assertions))]
#[path = "pages/page_stands_still.rs"]
mod page_stands_still;
#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_search.rs"]
mod preferences_pages_search;

#[cfg(target_os = "macos")]
#[path = "pages/preferences_pages_spacing.rs"]
mod preferences_pages_spacing;
#[cfg(target_os = "macos")]
#[path = "pages/preferences_search_list.rs"]
mod preferences_search_list;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_radio_slider_parity.rs"]
mod preferences_radio_slider_parity;

#[cfg(target_os = "macos")]
#[path = "window/preferences_rebuild_collapse.rs"]
mod preferences_rebuild_collapse;

#[cfg(target_os = "macos")]
#[path = "provider/core_values.rs"]
mod provider_core_values;

#[cfg(target_os = "macos")]
#[path = "provider/reader_conformance.rs"]
mod reader_conformance;

#[cfg(target_os = "macos")]
#[path = "rules/preferences_rule_editor_focus.rs"]
mod preferences_rule_editor_focus;

#[cfg(target_os = "macos")]
#[path = "rules/preferences_rule_editor_sheet.rs"]
mod preferences_rule_editor_sheet;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_rules_parity.rs"]
mod preferences_rules_parity;

#[cfg(target_os = "macos")]
#[path = "rules/preferences_rules_sheet.rs"]
mod preferences_rules_sheet;

#[cfg(target_os = "macos")]
#[path = "window/preferences_scroll_overflow.rs"]
mod preferences_scroll_overflow;

#[cfg(target_os = "macos")]
#[path = "window/preferences_sheet_reload.rs"]
mod preferences_sheet_reload;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_shell_parity.rs"]
mod preferences_shell_parity;

#[cfg(target_os = "macos")]
#[path = "shortcuts/preferences_shortcuts_focus.rs"]
mod preferences_shortcuts_focus;

#[cfg(target_os = "macos")]
#[path = "shortcuts/preferences_shortcuts_page.rs"]
mod preferences_shortcuts_page;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_shortcuts_parity.rs"]
mod preferences_shortcuts_parity;

#[cfg(target_os = "macos")]
#[path = "appearance/preferences_spacing.rs"]
mod preferences_spacing;

#[cfg(target_os = "macos")]
#[path = "parity/preferences_spacing_parity.rs"]
mod preferences_spacing_parity;

#[cfg(target_os = "macos")]
#[path = "window/preferences_surface.rs"]
mod preferences_surface;

#[cfg(target_os = "macos")]
#[path = "window/preferences_window_frame.rs"]
mod preferences_window_frame;

#[cfg(target_os = "macos")]
#[path = "window/preferences_window_stacking.rs"]
mod preferences_window_stacking;

#[cfg(target_os = "macos")]
#[path = "window/prefs_idle_layout.rs"]
mod prefs_idle_layout;

#[cfg(target_os = "macos")]
#[path = "rules/prefs_rules_window_pick.rs"]
mod prefs_rules_window_pick;

#[cfg(target_os = "macos")]
#[path = "window/prefs_single_window.rs"]
mod prefs_single_window;

#[cfg(target_os = "macos")]
#[allow(dead_code, unused_imports, clippy::items_after_test_module)]
#[path = "../examples/preferences_preview/dump.rs"]
mod dump;

#[cfg(target_os = "macos")]
#[path = "parity/preview_dump.rs"]
mod preview_dump;

#[cfg(target_os = "macos")]
#[path = "parity/keyboard_dump.rs"]
mod keyboard_dump;

#[cfg(target_os = "macos")]
#[path = "layouts/preview_plan.rs"]
mod preview_plan;

#[cfg(target_os = "macos")]
#[path = "appearance/preview_accent.rs"]
mod preview_accent;

#[cfg(target_os = "macos")]
#[path = "parts/probe.rs"]
mod probe;

#[cfg(target_os = "macos")]
#[path = "a11y/radio_group_ax.rs"]
mod radio_group_ax;

#[cfg(target_os = "macos")]
#[path = "rows/row_text_gives_way.rs"]
mod row_text_gives_way;

#[cfg(target_os = "macos")]
#[path = "rows/row_update.rs"]
mod row_update;

#[cfg(target_os = "macos")]
#[path = "rules/rules_looks.rs"]
mod rules_looks;

#[cfg(target_os = "macos")]
#[path = "rules/rules_verdict_fits.rs"]
mod rules_verdict_fits;

#[cfg(target_os = "macos")]
#[path = "window/shell_from_core_tree.rs"]
mod shell_from_core_tree;

#[cfg(target_os = "macos")]
#[path = "shortcuts/shortcut_chip_ax.rs"]
mod shortcut_chip_ax;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_language_switch.rs"]
mod sidebar_language_switch;

#[cfg(target_os = "macos")]
#[path = "a11y/sidebar_no_focus_ring.rs"]
mod sidebar_no_focus_ring;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_selected_line.rs"]
mod sidebar_selected_line;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_selected_contrast.rs"]
mod sidebar_selected_contrast;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_selection_fits.rs"]
mod sidebar_selection_fits;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_nav_badge.rs"]
mod sidebar_nav_badge;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_separator_width.rs"]
mod sidebar_separator_width;

#[cfg(target_os = "macos")]
#[path = "sidebar/sidebar_single_line.rs"]
mod sidebar_single_line;

#[cfg(target_os = "macos")]
#[path = "appearance/spacing_rects.rs"]
mod spacing_rects;

#[cfg(target_os = "macos")]
#[path = "appearance/spacing_units_fit.rs"]
mod spacing_units_fit;

#[cfg(target_os = "macos")]
#[path = "toast/toast.rs"]
mod toast;

#[cfg(target_os = "macos")]
#[path = "appearance/units_column.rs"]
mod units_column;

#[cfg(target_os = "macos")]
#[path = "window/pro_withdrawal_in_background.rs"]
mod pro_withdrawal_in_background;

#[cfg(target_os = "macos")]
#[path = "window/window_contract.rs"]
mod window_contract;

#[cfg(target_os = "macos")]
#[path = "window/rapid_moves.rs"]
mod rapid_moves;

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    // An unbundled test process that turns regular gets a Dock tile, and macOS can leave it
    // behind when the process is killed: only the cases that check the Dock opt back in.
    tessera_ui_macos::set_shown_window_policy(
        objc2_app_kit::NSApplicationActivationPolicy::Accessory,
    );
    common::run_cases(
        "native_views",
        &[
            #[cfg(debug_assertions)]
            "the_first_draw_is_not_empty_during_the_font_scan",
            "swap_playback",
            "areas_picture_size",
            "artwork_pixels",
            #[cfg(debug_assertions)]
            "appkit_artwork_full_conformance",
            "artwork_appearance_changes_offscreen",
            "push_button_ink",
            "tag_and_key_cap_ink",
            "choice_width_from_core",
            "control_widths",
            "fold_header_from_core",
            "first_window_fits_offscreen",
            "hud_icon_unbundled",
            "hud_notice_title",
            "status_signs_match_the_approved_artwork",
            "layouts_frames_solve",
            "layouts_matrix_popups",
            "menu_accelerator",
            "appkit_main_menu_about_dispatches",
            "menubar_parity",
            "native_failure_text",
            "peer_factory",
            "peer_factory_controls",
            "peer_factory_layout",
            "peer_factory_rows",
            "peer_factory_shell",
            "permission",
            "permission_description_fits",
            "permission_pill_announces",
            "permission_segment_accent_input",
            "appkit_native_accent_sidebar",
            "preview_dump",
            "preview_plan",
            #[cfg(debug_assertions)]
            "page_mounts_at_its_width",
            #[cfg(debug_assertions)]
            "another_layout_shows_its_picture_at_its_width",
            #[cfg(debug_assertions)]
            "a_picture_laid_out_first_shows_its_size",
            #[cfg(debug_assertions)]
            "a_real_change_of_width_shows_another_frame",
            #[cfg(debug_assertions)]
            "the_page_stands_still_when_its_pictures_arrive",
            #[cfg(debug_assertions)]
            "a_new_size_or_scale_prepares_another_picture",
            #[cfg(debug_assertions)]
            "visible_frame_does_not_block_a_full_budget_replacement",
            #[cfg(debug_assertions)]
            "closing_during_preparation_returns_the_reservation",
            "fit_measures_what_is_asked",
            "playback_ticks_stop_for_still_and_reduced_motion",
            "empty_picture_does_not_request_repeated_redraws",
            "probe",
            "recorder_draws_what_the_node_declares",
            "row_text_gives_way",
            "shortcuts_panel",
            "sidebar_nav_badge",
            "appkit_reader_conforms",
            "appkit_every_language_fits",
            "sidebar_selected_contrast",
            "missing_permission_box_space",
            "monitor_cards_in_a_narrow_window",
        ],
        &[
            #[cfg(debug_assertions)]
            (
                "the_first_draw_is_not_empty_during_the_font_scan",
                preview_plan::the_first_draw_is_not_empty_during_the_font_scan,
            ),
            ("rapid_move_native_conformance", rapid_moves::run),
            (
                "rule_move_space_with_desktop_focus",
                rapid_moves::rule_move_space_with_desktop_focus,
            ),
            ("accent_well_click", accent_well_click::run),
            ("swap_playback", swap_playback::run),
            ("artwork_pixels", artwork_pixels::run),
            #[cfg(debug_assertions)]
            (
                "appkit_artwork_full_conformance",
                artwork_pixels::appkit_artwork_full_conformance,
            ),
            (
                "artwork_appearance_changes_offscreen",
                artwork_pixels::artwork_appearance_changes_offscreen,
            ),
            (
                "open_window_repaints_artwork_on_appearance_change",
                artwork_pixels::open_window_repaints_artwork_on_appearance_change,
            ),
            ("areas_card_alignment", areas_card_alignment::run),
            ("areas_floating_tag", areas_floating_tag::run),
            ("areas_picture_size", areas_picture_size::run),
            #[cfg(debug_assertions)]
            ("page_mounts_at_its_width", page_mounts_at_its_width::run),
            #[cfg(debug_assertions)]
            (
                "another_layout_shows_its_picture_at_its_width",
                page_mounts_at_its_width::another_layout_shows_its_picture_at_its_width,
            ),
            #[cfg(debug_assertions)]
            (
                "a_picture_laid_out_first_shows_its_size",
                page_mounts_at_its_width::a_picture_laid_out_first_shows_its_size,
            ),
            #[cfg(debug_assertions)]
            (
                "a_real_change_of_width_shows_another_frame",
                page_mounts_at_its_width::a_real_change_of_width_shows_another_frame,
            ),
            #[cfg(debug_assertions)]
            ("page_opens_at_its_width", page_opens_at_its_width::run),
            #[cfg(debug_assertions)]
            (
                "the_page_stands_still_when_its_pictures_arrive",
                page_stands_still::run,
            ),
            (
                "fit_measures_what_is_asked",
                fit_measures_what_is_asked::run,
            ),
            ("areas_portrait_picture", areas_portrait_picture::run),
            ("areas_resolution_refresh", areas_resolution_refresh::run),
            (
                "monitor_cards_in_a_narrow_window",
                monitor_cards_narrow::run,
            ),
            ("areas_live_refresh", areas_live_refresh::run),
            ("chip_fill_appearance", chip_fill_appearance::run),
            ("push_button_ink", push_button_ink::run),
            ("chip_radius_and_tag_ink", chip_radius_and_tag_ink::run),
            (
                "tag_and_key_cap_ink",
                chip_radius_and_tag_ink::run_windowless,
            ),
            ("chips_wrap", chips_wrap::run),
            ("choice_width_from_core", choice_width_from_core::run),
            ("control_widths", control_widths::run),
            ("contributed_page", contributed_page::run),
            ("tab_walk", contributed_page::tab_walk),
            ("decorative_images_ax", decorative_images_ax::run),
            ("dock_while_prefs", dock_while_prefs::run),
            ("welcome_in_view", welcome_in_view::run),
            (
                "first_window_fits_offscreen",
                welcome_in_view::run_windowless,
            ),
            ("escape", escape::run),
            ("focus_ring_contrast", focus_ring_contrast::run),
            ("list_row_focus_ring", list_row_focus_ring::run),
            ("appkit_row_ring_conforms", list_row_focus_ring::conforms),
            (
                "appkit_changed_values_are_read",
                keyed_edits::changed_values,
            ),
            ("appkit_rule_result_is_heard", keyed_edits::rule_result),
            ("appkit_moved_rule_is_heard", keyed_edits::moved_rule),
            ("appkit_keys_reach_every_page", keyed_edits::every_page),
            ("fold_header_from_core", fold_header_from_core::run),
            ("header_unreadable_refresh", header_unreadable_refresh::run),
            ("headings_ax", headings_ax::run),
            ("hud_card_native", hud_card_native::run),
            ("shortcuts_panel", guide::run),
            ("hud_icon_unbundled", hud_icon_unbundled::run),
            ("card_badge", card_badge::run),
            ("hud_notice_title", hud_notice_title::run),
            ("status_signs_match_the_approved_artwork", status_signs::run),
            ("hud_notice_lifecycle", hud_notice_lifecycle::run),
            ("hud_swap_comparison", hud_notice_lifecycle::run_comparison),
            ("hud_notice_press", hud_notice_lifecycle::run_press),
            (
                "hud_notice_button_ink",
                hud_notice_lifecycle::run_button_ink,
            ),
            (
                "appkit_each_channel_shows_its_notice",
                notice_channels::each_channel_shows_its_notice,
            ),
            (
                "appkit_both_buttons_answer_on_both_channels",
                notice_channels::both_buttons_answer_on_both_channels,
            ),
            (
                "appkit_less_motion_on_the_next_card",
                notice_channels::less_motion_takes_effect_on_the_next_card,
            ),
            ("invisible_windows", invisible_windows::run),
            ("layouts_cycle_drag", layouts_cycle_drag::run),
            ("layouts_cycle_row_cjk", layouts_cycle_row_cjk::run),
            ("layouts_cycle_row_columns", layouts_cycle_row_columns::run),
            ("layouts_detail_press", layouts_detail_press::run),
            ("layouts_detail_click", layouts_detail_click::run),
            ("main_pane_slider", main_pane_slider::run),
            ("macos_count_moves_the_windows", count_live::run),
            ("layouts_frames_solve", layouts_frames_solve::run),
            ("layouts_matrix_popups", layouts_matrix_popups::run),
            ("menu_accelerator", menu_accelerator::run),
            ("appkit_main_menu_about_dispatches", main_menu_about::run),
            ("menubar_parity", menubar_parity::run),
            ("mouse_diagram_color", mouse_diagram_color::run),
            ("native_failure_text", native_failure_text::run),
            ("notices", notices::run),
            ("peer_factory", peer_factory::run),
            ("peer_factory_controls", peer_factory_controls::run),
            ("peer_factory_layout", peer_factory_layout::run),
            ("peer_factory_rows", peer_factory_rows::run),
            ("peer_factory_shell", peer_factory_shell::run),
            ("permission", permission::run),
            (
                "permission_description_fits",
                permission_description_fits::run,
            ),
            ("missing_permission_box_space", missing_box_space::run),
            ("permission_pill_announces", permission_pill_announces::run),
            ("preferences_about_parity", preferences_about_parity::run),
            ("preferences_areas_parity", preferences_areas_parity::run),
            ("preferences_dialogs", preferences_dialogs::run),
            (
                "preferences_layouts_parity",
                preferences_layouts_parity::run,
            ),
            ("preferences_mouse_parity", preferences_mouse_parity::run),
            ("preferences_narrow_areas", preferences_narrow_areas::run),
            ("preferences_narrow_form", preferences_narrow_form::run),
            ("preferences_narrow_german", preferences_narrow_german::run),
            ("preferences_narrow_mouse", preferences_narrow_mouse::run),
            ("preferences_narrow_rules", preferences_narrow_rules::run),
            (
                "preferences_narrow_shortcuts",
                preferences_narrow_shortcuts::run,
            ),
            (
                "preferences_narrow_spacing",
                preferences_narrow_spacing::run,
            ),
            ("preferences_narrow_wide", preferences_narrow_wide::run),
            ("preferences_new_pages", preferences_new_pages::run),
            ("appkit_every_language_fits", every_language_fits::run),
            ("preferences_pages_about", preferences_pages_about::run),
            (
                "preferences_pages_application",
                preferences_pages_application::run,
            ),
            ("preferences_pages_areas", preferences_pages_areas::run),
            ("preferences_pages_layouts", preferences_pages_layouts::run),
            ("preferences_pages_mouse", preferences_pages_mouse::run),
            ("preferences_pages_rules", preferences_pages_rules::run),
            ("preferences_pages_search", preferences_pages_search::run),
            ("preferences_search_list", preferences_search_list::run),
            ("preferences_pages_spacing", preferences_pages_spacing::run),
            (
                "preferences_radio_slider_parity",
                preferences_radio_slider_parity::run,
            ),
            (
                "preferences_rebuild_collapse",
                preferences_rebuild_collapse::run,
            ),
            (
                "permission_segment_accent_input",
                provider_core_values::check_reported_permission_accent,
            ),
            ("appkit_notice_symbols", || {
                provider_core_values::page_notice_looks_and_values(
                    objc2::MainThreadMarker::new().unwrap(),
                )
            }),
            ("appkit_notice_contrast", || {
                provider_core_values::the_hud_shows_and_speaks_what_the_core_built(
                    objc2::MainThreadMarker::new().unwrap(),
                )
            }),
            ("swap_offer_provider", || {
                provider_core_values::swap_offer_provider_shows_the_whole_offer_in_every_language(
                    objc2::MainThreadMarker::new().unwrap(),
                )
            }),
            ("appkit_new_version_capture", new_version_capture::run),
            ("appkit_native_accent_sidebar", || {
                let mtm = objc2::MainThreadMarker::new().expect("AppKit main thread");
                assert!(common::run_case(
                    mtm,
                    "appkit_native_accent_sidebar",
                    || {
                        provider_core_values::a_custom_accent_fills_the_slider_but_leaves_the_sidebar_native(mtm);
                    }
                ));
            }),
            ("appkit_live_accent_refresh", || {
                provider_core_values::a_system_accent_change_repaints_the_open_previews(
                    objc2::MainThreadMarker::new().expect("AppKit main thread"),
                );
            }),
            ("appkit_provider_core_values", || {
                let name = "appkit_provider_core_values";
                use tessera_backend_test_support::live_session::{needs_disposable_desktop, unrun};
                needs_disposable_desktop(name);
                if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
                    unrun(name, "GitHub Actions", "only the hosted Mac runs this case");
                    return;
                }
                provider_core_values::run();
            }),
            (
                "macos_monitor_rule_live",
                tessera_app_test_support::macos_monitor_rule_live::move_to_monitor,
            ),
            (
                "macos_monitor_rule_workspace_fallback_live",
                tessera_app_test_support::macos_monitor_rule_live::keep_source,
            ),
            (
                "preferences_rule_editor_focus",
                preferences_rule_editor_focus::run,
            ),
            (
                "preferences_rule_editor_sheet",
                preferences_rule_editor_sheet::run,
            ),
            ("preferences_rules_parity", preferences_rules_parity::run),
            ("preferences_rules_sheet", preferences_rules_sheet::run),
            (
                "preferences_scroll_overflow",
                preferences_scroll_overflow::run,
            ),
            ("preferences_sheet_reload", preferences_sheet_reload::run),
            ("preferences_shell_parity", preferences_shell_parity::run),
            (
                "preferences_shortcuts_focus",
                preferences_shortcuts_focus::run,
            ),
            (
                "preferences_shortcuts_page",
                preferences_shortcuts_page::run,
            ),
            (
                "preferences_shortcuts_parity",
                preferences_shortcuts_parity::run,
            ),
            ("preferences_spacing", preferences_spacing::run),
            (
                "preferences_spacing_parity",
                preferences_spacing_parity::run,
            ),
            ("preferences_surface", preferences_surface::run),
            ("preferences_window_frame", preferences_window_frame::run),
            (
                "preferences_window_widths",
                preferences_window_frame::run_widths,
            ),
            (
                "preferences_window_stacking",
                preferences_window_stacking::run,
            ),
            ("prefs_idle_layout", prefs_idle_layout::run),
            ("prefs_rules_window_pick", prefs_rules_window_pick::run),
            ("prefs_single_window", prefs_single_window::run),
            ("preview_accent", preview_accent::run),
            ("preview_dump", preview_dump::run),
            (
                "appkit_page_with_and_without_the_keyboard",
                keyboard_dump::run,
            ),
            ("appkit_reader_conforms", reader_conformance::run),
            ("preview_plan", preview_plan::run),
            #[cfg(debug_assertions)]
            (
                "a_new_size_or_scale_prepares_another_picture",
                preview_plan::a_new_size_or_scale_prepares_another_picture,
            ),
            #[cfg(debug_assertions)]
            (
                "visible_frame_does_not_block_a_full_budget_replacement",
                preview_plan::visible_frame_does_not_block_a_full_budget_replacement,
            ),
            #[cfg(debug_assertions)]
            (
                "closing_during_preparation_returns_the_reservation",
                preview_plan::closing_during_preparation_returns_the_reservation,
            ),
            (
                "playback_ticks_stop_for_still_and_reduced_motion",
                preview_plan::playback_ticks_stop_for_still_and_reduced_motion,
            ),
            (
                "empty_picture_does_not_request_repeated_redraws",
                preview_plan::empty_picture_does_not_request_repeated_redraws,
            ),
            ("probe", probe::run),
            ("radio_group_ax", radio_group_ax::run),
            ("row_text_gives_way", row_text_gives_way::run),
            ("row_update", row_update::run),
            ("rules_looks", rules_looks::run),
            ("rules_verdict_fits", rules_verdict_fits::run),
            ("shell_from_core_tree", shell_from_core_tree::run),
            ("shortcut_chip_ax", shortcut_chip_ax::run),
            (
                "recorder_draws_what_the_node_declares",
                shortcut_chip_ax::run_windowless,
            ),
            ("sidebar_language_switch", sidebar_language_switch::run),
            ("sidebar_nav_badge", sidebar_nav_badge::run),
            ("sidebar_no_focus_ring", sidebar_no_focus_ring::run),
            ("sidebar_selected_contrast", sidebar_selected_contrast::run),
            ("sidebar_selected_line", sidebar_selected_line::run),
            ("sidebar_selection_fits", sidebar_selection_fits::run),
            ("sidebar_separator_width", sidebar_separator_width::run),
            ("sidebar_single_line", sidebar_single_line::run),
            ("spacing_rects", spacing_rects::run),
            ("spacing_units_fit", spacing_units_fit::run),
            ("sync_folder_panel", sync_folder_panel::run),
            ("toast", toast::run),
            ("units_column", units_column::run),
            (
                "pro_withdrawal_in_background",
                pro_withdrawal_in_background::run,
            ),
            ("window_contract", window_contract::run),
            (
                "a_window_in_the_dock_comes_back_with_its_page",
                window_contract::a_window_in_the_dock_comes_back_with_its_page,
            ),
            (
                "a_hidden_app_comes_back_with_its_page",
                window_contract::a_hidden_app_comes_back_with_its_page,
            ),
            (
                "a_window_closed_before_the_app_hides_opens_on_the_first_page",
                window_contract::a_window_closed_before_the_app_hides_opens_on_the_first_page,
            ),
            (
                "a_question_stays_open_when_the_form_changes",
                window_contract::a_question_stays_open_when_the_form_changes,
            ),
            (
                "a_closed_window_takes_its_search_hits_along",
                window_contract::a_closed_window_takes_its_search_hits_along,
            ),
            (
                "pro_pages_follow_the_license_in_an_open_window",
                window_contract::pro_pages_follow_the_license_in_an_open_window,
            ),
        ],
    )
}
#[cfg(not(target_os = "macos"))]
fn main() -> std::process::ExitCode {
    fn case() {
        tessera_backend_test_support::live_session::unrun(
            "native_views",
            "macOS",
            "the AppKit runners need macOS",
        );
    }
    tessera_backend_test_support::runner::run_cases(
        "tessera-ui-macos",
        "native_views",
        &[("native_views", case)],
    )
}
