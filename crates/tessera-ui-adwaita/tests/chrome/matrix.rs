// SPDX-License-Identifier: GPL-3.0-or-later
//! The core's declared layout and roles reach the realized widgets in the compact and the wide
//! window, in the light and the dark appearance: the gallery strip's columns, an opened fold's
//! header and body, and the tester verdict's role.

use crate::appearance::WIDTHS;
use crate::support::looks;
use crate::{fold_open, gallery_grid, verdict_role};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_core_layout_and_roles_hold_at_both_widths_in_both_appearances() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            for width in WIDTHS {
                for dark in [false, true] {
                    gallery_grid::check(style, &look, width, dark);
                    fold_open::check(style, &look, width, dark);
                    verdict_role::check(style, &look, width, dark);
                }
            }
        }
    });
}
