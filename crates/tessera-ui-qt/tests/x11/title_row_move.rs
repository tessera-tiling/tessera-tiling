// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window moves when the empty part of its title row is dragged: the row asks the
//! window manager for the move, so only a real pointer on a managed window shows it.

use crate::accent_click::xdotool;
use crate::support;

crate::support::qt_tests! {
    fn dragging_the_empty_part_of_the_title_row_moves_the_window() {
        let (_state, root) = crate::window::open("en", |_| Ok(()));
        let place = || {
            ["x", "y"].map(|axis| -> f64 {
                let value = root.text_of("preferences", axis).expect("the window has a place");
                value.parse().expect("a number")
            })
        };
        let from = place();
        let [x, y, width, height] = root.item_rect("titlebar.icon").expect("the icon is drawn");
        let id = root.window_id().to_string();
        let start = [x + 2.0 * width, y + height / 2.0].map(|at| (at as i32).to_string());
        xdotool(&["windowfocus", "--sync", &id]);
        xdotool(&["mousemove", "--window", &id, &start[0], &start[1]]);
        xdotool(&["mousedown", "1"]);
        support::settle();
        for _ in 0..4 {
            xdotool(&["mousemove_relative", "--", "15", "10"]);
            support::settle();
        }
        xdotool(&["mouseup", "1"]);
        let moved = support::until(|| {
            let [left, top] = place();
            left >= from[0] + 30.0 && top >= from[1] + 20.0
        });
        assert!(moved, "the window went from {from:?} to {:?}", place());
        // Hidden before the process exits: a window still shown races its render thread.
        assert!(root.set_bool("visible", false));
        support::settle();
    }
}
