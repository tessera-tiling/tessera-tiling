// SPDX-License-Identifier: GPL-3.0-or-later
//! The resize step: each value the page offers works, and no stored value stops the start.

use crate::config::common;

use common::{apply_change, fixture, reopen};
use tessera_ui::PreferencesChange;

/// The page offers a resize step up to 100 %, so a file that holds it starts Tessera.
#[rstest::rstest]
#[case::smallest(1.0)]
#[case::largest(100.0)]
fn each_end_of_the_resize_step_works_now_and_after_a_restart(#[case] percent: f64) {
    let mut fx = fixture(common::CONFIG);
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowResizeStep(percent),
    )
    .unwrap();
    assert_eq!(fx.session.state().policy.resize_step, percent / 100.0);

    let mut again = reopen(&fx.config, &fx.shared);
    assert_eq!(again.state().policy.resize_step, percent / 100.0);
    again
        .handle(tessera_app::wiring::Input::Command(
            tessera_core::commands::Command::ExpandMain,
        ))
        .result
        .map(drop)
        .unwrap();
}

#[rstest::rstest]
#[case::whole_area("100", 1.0)]
#[case::outside_the_range("250", 0.05)]
fn a_stored_resize_step_never_stops_the_start(#[case] stored: &str, #[case] step: f64) {
    let fx = fixture(&format!("{}window-resize-step: {stored}\n", common::CONFIG));
    assert_eq!(fx.session.state().policy.resize_step, step);
}
