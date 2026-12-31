// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::provider::Design;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Measure;

#[test]
fn kde_primary_actions_have_the_approved_tint() {
    assert_eq!(
        DrawnValues::for_design(Design::Kde).primary_button_fill_alpha,
        0x4d
    );
}

#[test]
fn area_tags_have_a_pill_radius() {
    let drawn = DrawnValues::for_design(Design::Kde);
    assert_eq!(drawn.areas.tag.radius, 20);
    assert_eq!(drawn.areas.here.radius, 20);
}

/// The two places of the Pro and agents pages the tests above do not hold: the least height of a
/// feature row, and the outline of a card and of a tag. The prototype draws 72 px and 1 px.
#[test]
fn the_pro_and_agents_pages_have_the_approved_row_height_and_outlines() {
    let drawn = DrawnValues::for_design(Design::Kde);
    assert_eq!(
        DesignValues::metric(Measure::LicenseFeatureMinHeight),
        Some(72)
    );
    assert_eq!(drawn.card.border_width, 1);
    assert_eq!(drawn.areas.tag.border_width, 1);
}

/// A heading that asks for no weight takes the one of its look, of the page or of a group.
#[test]
fn a_heading_takes_the_weight_of_its_look_and_level() {
    use tessera_ui::toolkit::component::Look;
    use tessera_ui::toolkit::layout::Weight;

    let drawn = DrawnValues::for_design(Design::Kde);
    for (look, level, asked, weight) in [
        (Look::Plain, 1, Weight::Regular, Weight::Medium),
        (Look::Plain, 2, Weight::Regular, Weight::Semibold),
        (Look::FormHeading, 3, Weight::Regular, Weight::Heading),
        (Look::FormHeading, 3, Weight::Bold, Weight::Bold),
        (Look::Plain, 1, Weight::Bold, Weight::Bold),
    ] {
        assert_eq!(
            drawn.heading_weight(look, level, asked),
            weight,
            "{look:?} at {level}, {asked:?} asked"
        );
    }
}

/// `.list.form>.row`: a regular title before its control, a semibold one over its options.
#[test]
fn the_titles_of_form_rows_have_the_approved_weights() {
    use tessera_ui::toolkit::layout::Weight;

    let weights = DrawnValues::for_design(Design::Kde).weights;
    assert_eq!(weights.row_title, Weight::Medium);
    assert_eq!(weights.form_row_title, Weight::Regular);
    assert_eq!(weights.stacked_row_title, Weight::Semibold);
}
