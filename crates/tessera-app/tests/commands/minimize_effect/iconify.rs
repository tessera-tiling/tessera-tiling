// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A window past its size limits floats under the minimize policy: it is never iconified, and
/// no iconify order is sent.
#[test]
fn the_minimize_policy_floats_a_window_that_does_not_fit_instead_of_iconifying_it() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: minimize\n");
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(1),
        tessera_backend::facets::WindowMetadata {
            minimum_size: Some(tessera_backend::MinimumClientSize {
                width: 1200,
                height: 0,
            }),
            ..Default::default()
        },
    );
    fx.handle(Input::Start).unwrap();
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
    assert!(window.waits_for_space(), "the window floats");
}
