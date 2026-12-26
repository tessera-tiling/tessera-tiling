// SPDX-License-Identifier: GPL-3.0-or-later
//! The window limit is one value: what a shortcut sets is what Preferences shows, what the next
//! preference keeps and what the file holds.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use tessera_app::wiring::preferences_model;
use tessera_ui::PreferencesChange;

/// The limit in force, the one Preferences shows and the one in the file.
fn limits(fx: &mut Fixture, clock: &ManualClock) -> (usize, u32, u32) {
    clock.advance(tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
    fx.handle(Input::Tick).expect("the tick saves");
    let (saved, _) = tessera_config::load_config(&fx.config).expect("the file reads back");
    (
        fx.session.state().policy.window_max_count,
        preferences_model(&fx.session).general.window_max_count,
        saved.window_max_count,
    )
}

#[test]
fn a_window_limit_set_by_shortcut_is_shown_kept_and_saved() {
    let mut fx = fixture("layouts: [tall, wide]\nwindow-max-count: 3\n");
    let clock = fx.manual_clock();
    let press = |fx: &mut Fixture, id: &str| {
        fx.handle(Input::Action(id.to_owned()))
            .expect("the shortcut runs");
    };

    press(&mut fx, "increase-window-max-count");
    assert_eq!(limits(&mut fx, &clock), (4, 4, 4));

    apply_change(&mut fx.session, PreferencesChange::SetPadding(8)).expect("the padding applies");
    assert_eq!(
        limits(&mut fx, &clock),
        (4, 4, 4),
        "after another preference"
    );

    apply_change(&mut fx.session, PreferencesChange::SetWindowMaxCount(6))
        .expect("the limit applies");
    press(&mut fx, "decrease-window-max-count");
    assert_eq!(
        limits(&mut fx, &clock),
        (5, 5, 5),
        "from the value Preferences set"
    );

    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(
        restarted.state().policy.window_max_count,
        5,
        "after a restart"
    );
}
