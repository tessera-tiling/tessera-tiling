// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn button_inline_padding_is_declared_per_design() {
    assert_eq!(
        DrawnValues::for_design(Design::Kde).button_padding_inline,
        13
    );
    assert_eq!(DrawnValues::DEFAULT.button_padding_inline, 13);
    assert_eq!(
        DrawnValues::for_design(Design::MacOs).button_padding_inline,
        11
    );
}

#[test]
fn button_gap_and_icon_are_declared_from_the_shared_block() {
    for design in [Design::Kde, Design::MacOs] {
        let values = DrawnValues::for_design(design);
        assert_eq!((values.button_gap, values.button_icon_size), (7, 18));
    }
}
