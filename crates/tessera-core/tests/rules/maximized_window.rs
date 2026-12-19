// SPDX-License-Identifier: GPL-3.0-or-later
//! A maximized window is left alone like a fullscreen one: it takes no tiling
//! slot and the rules report why. It tiles again once it leaves the state.

use crate::rules::windows::window_on;
use tessera_core::observed::Observed;

use tessera_core::geometry::Rect;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{FloatReason, WindowRuleSet, should_float};

fn window_state(maximized: bool) -> Window {
    let mut w = window_on(1, OutputId::new(0), WorkspaceId::new(0));
    w.observed.maximized = Observed::Known(maximized);
    w.observed.client = Rect::new(0, 0, 1920, 1056);
    w
}

#[test]
fn maximized_window_is_out_of_tiling_with_its_own_reason() {
    let rules = WindowRuleSet::default();
    assert!(!window_state(true).placement().is_tiled());
    assert_eq!(
        should_float(&window_state(true), &rules),
        FloatReason::Maximized
    );
}

#[test]
fn window_tiles_again_after_leaving_maximized() {
    let rules = WindowRuleSet::default();
    assert!(window_state(false).placement().is_tiled());
    assert_eq!(
        should_float(&window_state(false), &rules),
        FloatReason::NotFloating
    );
}
