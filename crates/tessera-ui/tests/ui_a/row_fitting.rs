// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::component::{Look, NodeKind, TagTone};
use tessera_ui::toolkit::layout::{
    Axis, Compact, RowMeasure, combo_label_lookup_continues, combo_row_form, form_child_kind,
    form_child_track, form_grid_columns, form_row_across, responsive_row_stacks,
};

#[test]
fn a_wide_window_row_counts_its_first_cluster_before_stacking() {
    let fixed = || 80;
    let first = || 30;
    assert!(!responsive_row_stacks(
        false,
        Look::WindowRow,
        Compact::Keep,
        RowMeasure {
            room: 158,
            gap: 8,
            min_text: 40
        },
        fixed,
        first
    ));
    assert!(responsive_row_stacks(
        false,
        Look::WindowRow,
        Compact::Keep,
        RowMeasure {
            room: 157,
            gap: 8,
            min_text: 40
        },
        fixed,
        first
    ));
    assert!(!responsive_row_stacks(
        false,
        Look::Plain,
        Compact::Keep,
        RowMeasure {
            room: 80,
            gap: 8,
            min_text: 40
        },
        || unreachable!(),
        || unreachable!()
    ));
}

#[test]
fn a_trailing_switch_keeps_one_line_but_notes_take_the_grid() {
    assert!(form_row_across(true, true, true, true));
    assert!(!form_row_across(true, true, true, false));
    assert!(!form_row_across(false, true, true, true));
    let note = form_child_kind(Look::FormRow, Look::Tag(TagTone::Muted), NodeKind::Info);
    assert_eq!(note, NodeKind::Note);
    assert_eq!(
        form_child_kind(Look::Plain, Look::Tag(TagTone::Muted), NodeKind::Info),
        NodeKind::Info
    );
    assert_eq!(form_child_track(note, 3), (3, true, 0));
    assert_eq!(form_child_track(NodeKind::Info, 3), (1, false, -1));
    assert_eq!(form_grid_columns(true, true, true, true, true), 4);
    assert_eq!(form_grid_columns(false, false, true, true, false), 3);
    assert_eq!(form_grid_columns(false, false, false, false, true), 2);
}

#[test]
fn a_compact_combo_stacks_and_stops_lookup_after_121_misses() {
    let form = combo_row_form(true);
    assert_eq!(form.axis, Axis::Vertical);
    assert!(form.expand_value);
    assert_eq!(form.value_anchor, 0.0);
    let wide = combo_row_form(false);
    assert_eq!(wide.axis, Axis::Horizontal);
    assert!(!wide.expand_value);
    assert_eq!(wide.value_anchor, 1.0);
    assert!(combo_label_lookup_continues(120));
    assert!(!combo_label_lookup_continues(121));
}

#[test]
fn complete_units_keep_their_nested_geometry_and_other_items_do_not() {
    use tessera_ui::toolkit::layout::{form_measures_whole, form_trailing_switch};
    let trailing = form_trailing_switch(true, 1, true);
    assert!(form_measures_whole(
        false, true, false, trailing, "row", false
    ));
    let two_switches = form_trailing_switch(true, 2, true);
    assert!(!form_measures_whole(
        false,
        true,
        false,
        two_switches,
        "row",
        false
    ));
    assert!(form_measures_whole(
        false, false, true, false, "actions", false
    ));
    assert!(!form_measures_whole(
        false, false, false, false, "actions", false
    ));
    assert!(form_measures_whole(
        false, false, false, false, "heading", true
    ));
    assert!(!form_measures_whole(
        false, false, false, false, "heading", false
    ));
}
