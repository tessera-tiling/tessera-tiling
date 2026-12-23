// SPDX-License-Identifier: GPL-3.0-or-later
//! The pixel values the WinUI pages draw at: the indent of the radio
//! column and of the row title.

use tessera_ui::provider::Design;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::assert_eq;
use tessera_ui_windows::PrefsMetrics;

#[test]
fn the_radio_column_and_row_title_start_inside_the_card_border_and_pad() {
    let card = DrawnValues::for_design(Design::Windows).card;
    let inset = card.border_width + card.padding_inline;
    assert_eq!(PrefsMetrics::RADIO_INDENT_PX, inset);
    assert_eq!(PrefsMetrics::ROW_TITLE_INSET_PX, inset);
}
