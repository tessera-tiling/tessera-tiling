// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::drawn::DrawnValues;

#[test]
fn drop_down_shows_eight_rows_by_default() {
    assert_eq!(DrawnValues::DEFAULT.drop_down_rows, 8);
}
