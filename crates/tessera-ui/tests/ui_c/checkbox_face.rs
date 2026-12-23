// SPDX-License-Identifier: GPL-3.0-or-later
//! The face of an unchecked check box: its border is the secondary text colour at the share
//! of its opacity that lands on the prototype's grey over the face, in each theme.
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;

#[test]
fn the_unchecked_box_border_uses_secondary_text_with_theme_specific_opacity() {
    let drawn = DrawnValues::DEFAULT;
    let light = drawn.light.checkbox_face.border;
    let dark = drawn.dark.checkbox_face.border;
    assert_eq!(light.role, Color::SecondaryText);
    assert_eq!(dark.role, Color::SecondaryText);
    assert_ne!(light.alpha, dark.alpha);
}
