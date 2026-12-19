// SPDX-License-Identifier: GPL-3.0-or-later
//! The core declares the least height a window takes on a screen: the spec's minimum capped to
//! the room, so a library only applies it and never clamps the minimum itself.

use tessera_ui::toolkit::layout::{Size, WindowSpec};

fn room(height: u32) -> Size {
    Size {
        width: 10_000,
        height,
    }
}

#[test]
fn a_room_shorter_than_the_minimum_caps_the_least_height_to_the_room() {
    let spec = WindowSpec::PREFERENCES;
    let short = spec.min_height() - 100;
    assert_eq!(spec.fit_min_height(room(short)), short);
    assert_eq!(spec.fit_min_height(room(0)), 0);
}

#[test]
fn a_taller_room_leaves_the_least_height_at_the_minimum() {
    let spec = WindowSpec::PREFERENCES;
    assert_eq!(
        spec.fit_min_height(room(spec.min_height())),
        spec.min_height()
    );
    assert_eq!(
        spec.fit_min_height(room(spec.height() + 400)),
        spec.min_height()
    );
    assert_eq!(spec.fit_min_height(room(u32::MAX)), spec.min_height());
}

#[test]
fn the_least_height_never_exceeds_the_fitted_height() {
    let spec = WindowSpec::PREFERENCES;
    for height in [
        0,
        100,
        spec.min_height() - 1,
        spec.min_height(),
        spec.height(),
        5_000,
    ] {
        let available = room(height);
        assert!(spec.fit_min_height(available) <= spec.fit(available).height);
    }
}
