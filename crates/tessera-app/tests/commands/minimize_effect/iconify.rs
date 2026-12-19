// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A window past its size limits floats under the minimize policy: it is never iconified, and
/// no iconify order is sent.
#[test]
fn the_minimize_policy_floats_a_window_that_does_not_fit_instead_of_iconifying_it() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: minimize\n");
    fx.push_event(refusal());
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("minimize:"))
    );
    let state = fx.session.state();
    let window = state.window(WindowId::new(1)).unwrap();
    assert_eq!(
        state.effective_minimized(window),
        tessera_core::observed::Observed::Known(false)
    );
    assert!(window.model.floating_by_overflow, "the window floats");
}
