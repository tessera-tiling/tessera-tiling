// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn gnome_control_metrics_are_declared_for_their_roles() {
    let values = DrawnValues::for_design(Design::Gnome);
    assert_eq!(values.nav_font_size, 15);
    assert_eq!(values.group_heading_font_size, 15);
    assert_eq!(values.button_font_size, 15.0);
    assert_eq!(values.group_heading_line_height, 21.75);
    assert_eq!(values.button_padding_block, 5);
    assert_eq!(values.button_radius, 9);
    assert_eq!(values.spin_min_height, 33.75);
    assert_eq!(values.switch_width, 46);
    assert_eq!(values.switch_height, 26);
    assert_eq!(values.scale_min_height, 16);
}

#[test]
fn kde_button_font_size_preserves_fractional_pixels() {
    assert_eq!(DrawnValues::for_design(Design::Kde).button_font_size, 13.5);
}

#[test]
fn every_design_has_control_metrics() {
    for design in [
        Design::Gnome,
        Design::Kde,
        Design::MacOs,
        Design::Windows,
        Design::Xfce,
    ] {
        let values = DrawnValues::for_design(design);
        assert!(values.nav_font_size > 0);
        assert!(values.group_heading_font_size > 0);
        assert!(values.button_font_size > 0.0);
        assert!(values.group_heading_line_height > 0.0);
        assert!(values.button_padding_block > 0);
        assert!(values.button_radius > 0);
        assert!(values.spin_min_height > 0.0);
        assert!(values.switch_width > 0);
        assert!(values.switch_height > 0);
        assert!(values.scale_min_height > 0);
    }
}
