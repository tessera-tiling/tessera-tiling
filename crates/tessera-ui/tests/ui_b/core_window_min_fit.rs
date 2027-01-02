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

#[test]
fn a_window_keeps_its_height_when_the_monitor_or_the_scale_changes() {
    let spec = WindowSpec::PREFERENCES;
    let tall = spec.height() + 120;
    assert_eq!(spec.keep_height(tall, room(tall + 500)), tall, "larger");
    assert_eq!(spec.keep_height(tall, room(700)), 700, "smaller");
    // 1400 px of room are 1400 logical pixels at 100 percent and 933 at 150 percent.
    assert_eq!(spec.keep_height(tall, room(1400)), tall, "100 percent");
    assert_eq!(spec.keep_height(tall, room(933)), tall, "150 percent");
    assert_eq!(spec.keep_height(1400, room(933)), 933, "it still fits");
    assert_eq!(spec.keep_height(0, room(1400)), spec.min_height());
    let low = spec.min_height() - 100;
    assert_eq!(
        spec.keep_height(tall, room(low)),
        low,
        "under the least height"
    );
}
