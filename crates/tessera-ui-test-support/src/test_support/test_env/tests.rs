// SPDX-License-Identifier: GPL-3.0-or-later
use super::{GTK_ROUTES, gtk_route, gtk_route_accepts};

#[test]
fn registered_routes_are_unique_and_match_their_required_profile() {
    let mut names = std::collections::BTreeSet::new();
    for line in GTK_ROUTES.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        assert_eq!(fields.len(), 4);
        assert!(
            names.insert((fields[0], fields[1])),
            "duplicate route {line}"
        );
        assert_eq!(
            gtk_route(fields[0], fields[1]),
            Some((fields[2], fields[3]))
        );
        assert!(matches!(
            (fields[2], fields[3]),
            ("xfce", "xfce") | ("gnome", "gnome") | ("linux", "all")
        ));
    }
    let expected = [
        ("tessera-ui-gtk", "shortcuts_panel_reads_widgets"),
        ("tessera-ui-adwaita", "shortcuts_panel_reads_widgets"),
        (
            "tessera-ui-gtk::provider_core_values",
            "the_previews_repaint_when_the_system_accent_changes",
        ),
        (
            "tessera-ui-adwaita::provider_core_values",
            "the_previews_repaint_when_the_system_accent_changes",
        ),
        (
            "tessera-ui-adwaita::parity",
            "widget_looks::the_preview_keeps_its_palette_in_both_looks",
        ),
        (
            "tessera-ui-adwaita::preferences",
            "areas::accent_focus::selected_area_and_focus_follow_the_accent",
        ),
        (
            "tessera-ui-adwaita::chrome",
            "baseline_warnings::the_libadwaita_preferences_window_logs_only_the_expected_warnings",
        ),
        (
            "tessera-ui-gtk-toolkit",
            "hud::tests::hud_thumbnail_follows_the_theme_accent",
        ),
        (
            "tessera-ui-gtk-toolkit",
            "hud::tests::a_failure_shows_a_sign_before_its_first_word",
        ),
        (
            "tessera-ui-gtk-toolkit",
            "preferences::pictures::layout_preview::tests::high_contrast_spacing_outlines_use_ink",
        ),
        (
            "tessera-ui-gtk-toolkit",
            "preferences::pictures::occlusion::a_minimized_window_holds_its_picture_still_until_it_is_restored",
        ),
        (
            "tessera-ui-gtk-toolkit::hud",
            "hud_card_capture::the_card_is_translucent_and_round_only_while_the_display_composites",
        ),
        (
            "tessera-ui-gtk-toolkit::hud",
            "hud_first_frame::the_first_frame_of_the_hud_is_never_black_or_an_empty_card",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_areas",
            "layout_preview_geometry::a_diagram_is_stroked_in_the_accent_the_core_says",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_areas",
            "layout_preview_geometry::the_layout_picture_sits_in_the_screen_area_the_core_declares",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_areas",
            "layout_preview_geometry::the_spacing_picture_shows_as_many_windows_as_the_core_says",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_navigation",
            "preferences_hidpi_navigation::initial_section_paints_its_focus_ring_once_the_keyboard_is_used",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_settings",
            "xfce_controls::the_xfce_layout_row_focus_ring_reads_on_its_dark_ground",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_settings",
            "xfce_controls::the_xfce_spacing_preview_has_one_frame_and_fits_the_column",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_window",
            "style_look_parity::accent_ring::each_look_takes_the_accent_it_declares",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_window",
            "style_look_parity::accent_ring::the_item_ring_width_follows_each_look_and_only_the_item_rings",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_window",
            "about_health_strip::the_health_cards_hold_the_glyph_and_gap_the_core_reserves",
        ),
        (
            "tessera-ui-gtk-toolkit::preferences_window",
            "dialog_fit_430::the_add_sheet_is_modal_inside_xfce_owners_at_both_sizes_and_schemes",
        ),
        (
            "tessera-ui-gtk-toolkit::probe",
            "the_page_head_action_ends_the_head_line",
        ),
        (
            "tessera-ui-gtk-toolkit::src_units",
            "palette::cycle_focus::cycle_and_add_focus_rings_use_the_custom_accent",
        ),
        (
            "tessera-ui-gtk-toolkit::src_units",
            "palette_c::danger_follows_theme_error_colour",
        ),
        (
            "tessera-ui-gtk-toolkit::src_units",
            "rules::contrast_focus::focused_control_ring_tracks_user_accent_in_both_schemes",
        ),
    ];
    for (binary, case) in expected {
        assert!(
            names.contains(&(binary, case)),
            "unregistered GTK live case {binary} {case}"
        );
    }
    let borders = [
        ("tessera-ui-gtk", "the_cycle_list_has_one_border"),
        ("tessera-ui-adwaita", "the_cycle_list_has_one_round_border"),
    ];
    let of_both_looks = [
        "cycle_list::the_ring_of_a_cycle_row_is_whole_and_only_the_keyboard_shows_it",
        "keyed_edits::a_reader_hears_the_new_place_of_a_moved_rule",
        "keyed_edits::a_reader_hears_the_new_value_of_a_control",
        "keyed_edits::a_reader_hears_the_result_of_the_rule_tester",
        "notice_click::a_click_on_a_notice_button_leaves_the_focus_in_the_other_window",
        "reader::a_reader_is_given_what_the_core_says_of_each_control",
        "reduced_motion::the_card_is_complete_in_its_first_frame_without_motion",
        "reduced_motion::the_layout_pictures_stand_still_without_motion",
        "selected_page::the_open_page_is_the_one_selected_row_with_a_sharp_symbol",
        "whole_texts::every_text_is_whole_in_a_narrow_window",
        "whole_texts::every_text_is_whole_in_a_wide_window",
    ];
    for (package, border) in borders {
        let binary = format!("{package}::provider_core_values");
        let border = format!("cycle_list::{border}");
        for case in of_both_looks.into_iter().chain([border.as_str()]) {
            assert!(
                names.contains(&(binary.as_str(), case)),
                "unregistered GTK live case {binary} {case}"
            );
        }
    }
    assert_eq!(
        names.len(),
        expected.len() + borders.len() * (of_both_looks.len() + 1)
    );
    assert_eq!(gtk_route("missing", "missing"), None);
    assert!(gtk_route_accepts(
        "tessera-ui-gtk-toolkit::probe",
        "the_page_head_action_ends_the_head_line",
        "xfce:42"
    ));
    assert!(!gtk_route_accepts(
        "tessera-ui-gtk-toolkit::probe",
        "the_page_head_action_ends_the_head_line",
        "all:42"
    ));
    assert!(!gtk_route_accepts("missing", "missing", "xfce:42"));
}
