// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn kde_primary_actions_have_the_approved_tint() {
    assert_eq!(
        DrawnValues::for_design(Design::Kde).primary_button_fill_alpha,
        0x4d
    );
}
