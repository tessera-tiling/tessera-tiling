// SPDX-License-Identifier: GPL-3.0-or-later
use super::{PaddedButtonSize, padded_button_size};
use rstest::rstest;
use tessera_ui_test_support::assert_eq;

#[test]
fn an_icon_only_button_keeps_its_native_geometry() {
    assert_eq!(padded_button_size(30.0, 20.0, 13, 1, false), None);
}

#[rstest]
#[case::native_intrinsic(80.0, 18.0, 13, 1, 14.0, 80.0)]
#[case::long_caption(150.0, 134.0, 13, 1, 14.0, 162.0)]
#[case::no_intrinsic_floor(0.0, 18.0, 13, 1, 14.0, 46.0)]
#[case::different_declared_padding(150.0, 134.0, 6, 2, 8.0, 150.0)]
#[case::larger_native_content(200.0, 176.0, 13, 1, 14.0, 204.0)]
#[case::flush(40.0, 42.0, 0, 0, 0.0, 42.0)]
fn native_content_keeps_the_declared_padding(
    #[case] intrinsic: f64,
    #[case] content: f64,
    #[case] padding: u32,
    #[case] border: u32,
    #[case] inset: f64,
    #[case] width: f64,
) {
    assert_eq!(
        padded_button_size(intrinsic, content, padding, border, true),
        Some(PaddedButtonSize {
            inline_inset: inset,
            width
        })
    );
}
