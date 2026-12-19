// SPDX-License-Identifier: GPL-3.0-or-later
//! The stacking the app wiring applies for each surface: the Preferences
//! window stacks like any other window, and the HUD stays above the windows of
//! other applications.

#![allow(unused_imports)]

#[allow(unused_imports)]
use crate::config::common;
use common::{CONFIG, fixture};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tessera_app::wiring::SessionStacking;
use tessera_core::layout::WindowId;
use tessera_ui::stacking::{Stacking, StackingOutcome, WindowStacking};
use tessera_ui::toolkit::id::Surface;

fn session_stacking() -> SessionStacking {
    let fixture = fixture(CONFIG);
    SessionStacking::new(
        Rc::new(RefCell::new(fixture.session)),
        Rc::new(Cell::new("en")),
    )
}

#[test]
fn preferences_window_stacks_like_any_other_window() {
    let stacking = session_stacking();

    assert_eq!(Surface::Preferences.stacking(), Stacking::Normal);
    // Normal asks nothing of the session: the window already stacks like any
    // other, so the wiring reports it applied.
    assert_eq!(
        stacking.apply(Surface::Preferences, Some(WindowId::new(0x40_0001))),
        StackingOutcome::Applied
    );
}

#[test]
fn hud_stacks_above_the_windows_of_other_applications() {
    let stacking = session_stacking();

    assert_eq!(Surface::Hud.stacking(), Stacking::Above);
    // Above is asked of the session through the wiring. The fake backend has
    // no window-above operation: the port says so before the request, and the
    // request answers that it cannot: never a silent success.
    assert!(!stacking.supports_above());
    assert_eq!(
        stacking.apply(Surface::Hud, Some(WindowId::new(0x40_0001))),
        StackingOutcome::Unsupported
    );
}
