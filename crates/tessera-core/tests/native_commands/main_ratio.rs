// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::commands::{MAX_MAIN_RATIO, MIN_MAIN_RATIO, clamp_main_ratio};

#[test]
fn out_of_bounds_ratios_land_on_the_core_bounds() {
    assert_eq!(clamp_main_ratio(0.0), MIN_MAIN_RATIO);
    assert_eq!(clamp_main_ratio(-3.0), MIN_MAIN_RATIO);
    assert_eq!(clamp_main_ratio(1.0), MAX_MAIN_RATIO);
    assert_eq!(clamp_main_ratio(7.0), MAX_MAIN_RATIO);
}

#[test]
fn in_bounds_ratio_is_kept() {
    assert_eq!(clamp_main_ratio(0.5), 0.5);
}
