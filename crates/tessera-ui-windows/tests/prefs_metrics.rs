// SPDX-License-Identifier: GPL-3.0-or-later
//! The pixel values the WinUI pages draw at: the row title weight, the radio glyph and the
//! indent of the radio column and of the row title.

use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui_test_support::assert_eq;
use tessera_ui_windows::PrefsMetrics;

#[test]
fn the_row_title_weight_is_medium() {
    assert_eq!(PrefsMetrics::ROW_TITLE_WEIGHT, Weight::Medium);
}

#[test]
fn the_radio_glyph_is_the_native_radio_button_ellipse() {
    // WinUI `RadioButton`: a 20 epx `OuterEllipse`.
    assert_eq!(PrefsMetrics::RADIO_GLYPH_PX, 20);
}

#[test]
fn the_radio_column_and_row_title_start_inside_the_card_border_and_pad() {
    let card = DrawnValues::for_design(Design::Windows).card;
    let inset = card.border_width + card.padding_inline;
    assert_eq!(PrefsMetrics::RADIO_INDENT_PX, inset);
    assert_eq!(PrefsMetrics::ROW_TITLE_INSET_PX, inset);
}
