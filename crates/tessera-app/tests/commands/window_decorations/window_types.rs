// SPDX-License-Identifier: GPL-3.0-or-later
//! Window types and modal windows: the ones the policy leaves alone.

use crate::window_decorations::fake::id;
use crate::window_decorations::fixture::{
    HIDE_TILED, fixture, fixture_with, hides, restores, set_modal,
};
use tessera_app::wiring::Input;
use tessera_backend::WindowType;
use tessera_backend::facets::WindowMetadata;

/// A dock is neither hidden nor restored; tiled windows around it still are.
#[test]
fn a_window_the_adapter_never_decorates_is_neither_hidden_nor_restored() {
    let mut fx = fixture_with(HIDE_TILED, |shared, _| {
        shared.metadata.lock().unwrap().insert(
            id(2),
            WindowMetadata {
                window_types: vec![WindowType::Dock],
                ..WindowMetadata::default()
            },
        );
    });
    fx.tick();
    fx.tick();
    fx.session.handle(Input::Shutdown).result.unwrap();

    let calls = fx.decor.calls();
    assert!(
        !hides(&calls).contains(&2) && !restores(&calls).contains(&2),
        "{calls:?}"
    );
    assert_eq!(
        hides(&calls),
        vec![1],
        "the tiled window is still hidden: {calls:?}"
    );
}

#[test]
fn modal_dialog_windows_are_unmanaged_for_tiling_and_never_hidden_under_hide_tiled() {
    // Window 2 is classified as a modal dialog: its WindowState has modal = true,
    // and its WindowMetadata marks it as a Dialog.
    let mut fx = fixture_with(HIDE_TILED, |shared, _| {
        let mut inv = shared.inventory.lock().unwrap();
        let win = inv
            .as_mut()
            .unwrap()
            .windows
            .iter_mut()
            .find(|w| w.window == id(2))
            .unwrap();
        win.state.modal = tessera_core::observed::Observed::Known(true);
        shared.metadata.lock().unwrap().insert(
            id(2),
            WindowMetadata {
                window_types: vec![WindowType::Dialog],
                ..WindowMetadata::default()
            },
        );
    });

    fx.tick();
    fx.tick();

    let calls = fx.decor.calls();
    // Window 1 is normal and tiled: its decorations are hidden under hide-tiled.
    assert!(
        hides(&calls).contains(&1),
        "tiled window 1 is hidden under hide-tiled: {calls:?}"
    );
    // Window 2 is modal: modal windows are not tileable and float, so their decorations
    // must never be stripped under hide-tiled.
    assert!(
        !hides(&calls).contains(&2),
        "modal window 2 must never have its decorations hidden: {calls:?}"
    );
    assert!(
        !fx.decor.is_hidden(id(2)),
        "modal window 2 decorations remain active"
    );
    assert!(
        fx.decor.is_hidden(id(1)),
        "tiled window 1 decorations are hidden"
    );
}

#[test]
fn a_tiled_window_that_becomes_modal_restores_its_decorations() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();

    // Initially windows 1 and 2 are tiled, so both have their decorations hidden.
    let calls = fx.decor.take();
    assert_eq!(hides(&calls), vec![1, 2], "both tiled initially: {calls:?}");
    assert!(fx.decor.is_hidden(id(1)));
    assert!(fx.decor.is_hidden(id(2)));

    // Window 2 becomes modal (e.g. user triggers a modal dialog).
    // Modal state is unmanaged for tiling, so it leaves tiling and restores decorations.
    set_modal(&fx.shared, id(2), true);
    fx.tick();
    fx.tick();

    let calls = fx.decor.take();
    assert!(
        restores(&calls).contains(&2),
        "window 2 transitioning to modal must have its decorations restored: {calls:?}"
    );
    assert!(
        !fx.decor.is_hidden(id(2)),
        "modal window 2 decorations are visible"
    );
    assert!(fx.decor.is_hidden(id(1)), "window 1 remains tiled and bare");
}
