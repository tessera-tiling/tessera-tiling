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
