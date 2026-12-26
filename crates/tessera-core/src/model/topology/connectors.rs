// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn only_a_listed_prefix_followed_by_a_dash_is_built_in() {
    for name in ["eDP-1", "LVDS-1", "DSI-1", "eDP-2-1"] {
        assert!(is_builtin_name(name), "{name} is built in");
    }
    for name in ["", "eDP", "eDPX-1", "XeDP-1", "DP-1-eDP", "HDMI-1"] {
        assert!(!is_builtin_name(name), "{name} is not built in");
    }
}
