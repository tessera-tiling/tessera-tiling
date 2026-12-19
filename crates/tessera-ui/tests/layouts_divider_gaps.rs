// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn the_detail_card_divider_offsets_add_up_to_the_prototypes() {
    let drawn = DrawnValues::DEFAULT;
    let detail = drawn.look_box(Look::Detail).expect("a box");
    let knobs = drawn.look_box(Look::Knobs).expect("a box");
    let actions = drawn.look_box(Look::Actions).expect("a box");

    // `.detail gap:12`, `.knobs gap:10`, `.actions gap:4px 6px` of the prototype stylesheet.
    assert_eq!(detail.gap, Some(drawn.layouts.detail_gap));
    assert_eq!(knobs.gap, Some(drawn.layouts.knobs_gap));
    assert_eq!(actions.gap, Some(drawn.layouts.actions_gap_block));
    assert_eq!(drawn.layouts.detail_gap, 12);
    assert_eq!(drawn.layouts.knobs_gap, 10);
    assert_eq!(drawn.layouts.actions_gap_block, 4);

    // Description to divider: 12+10; ruler to second divider: 12+4.
    assert_eq!(detail.gap.unwrap() + knobs.gap.unwrap(), 22);
    assert_eq!(detail.gap.unwrap() + actions.gap.unwrap(), 16);
}
