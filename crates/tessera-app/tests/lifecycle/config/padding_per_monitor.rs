// SPDX-License-Identifier: GPL-3.0-or-later
//! The screen padding reaches every monitor, also when each has a layout of its own.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_core::geometry::{Insets, Rect};
use tessera_ui::PreferencesChange;

fn frame(fx: &Fixture, window: u64) -> Rect {
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = &inventory.as_ref().expect("the desk has windows").windows;
    windows
        .iter()
        .find(|one| one.window == tessera_backend::WindowId::new(window))
        .expect("the window is on the desk")
        .frame
}

/// With a layout for each monitor the padding still belongs to every monitor: the edit
/// reaches both at once, and turning it off gives the space back on both.
#[test]
fn a_screen_padding_edit_reaches_every_monitor_with_a_layout_of_its_own() {
    let mut fx = fixture_with(
        "independent-layouts-per-output: true\nlayouts: [tall]\n",
        Some(snapshot()),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Tick).result.unwrap();
    for (padding, a, b) in [
        (
            20,
            [rect(20, 20, 480, 760), rect(500, 20, 480, 760)],
            rect(1020, 20, 960, 760),
        ),
        (
            0,
            [rect(0, 0, 500, 800), rect(500, 0, 500, 800)],
            rect(1000, 0, 1000, 800),
        ),
    ] {
        apply_change(&mut fx.session, PreferencesChange::SetPadding(padding)).unwrap();
        fx.session.handle(Input::Tick).result.unwrap();
        assert_eq!([1, 2].map(|window| frame(&fx, window)), a);
        assert_eq!(frame(&fx, 3), b);
    }
    apply_change(&mut fx.session, PreferencesChange::SetPadding(20)).unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    let mut slots = fx.session.state().layouts().values();
    assert!(
        slots.all(|slot| slot.options.margins == Insets::default()),
        "a stored layout has no copy of the padding"
    );
}
