// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn a_knob_keeps_a_gap_between_its_label_and_its_value() {
    let knob = DrawnValues::DEFAULT.look_box(Look::Knob).expect("a box");
    assert_eq!(knob.gap, Some(DrawnValues::DEFAULT.layouts.knob_gap));
    assert_eq!(DrawnValues::DEFAULT.layouts.knob_gap, 10);
}
