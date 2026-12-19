// SPDX-License-Identifier: GPL-3.0-or-later
//! `new-windows-to-main` through the session: a window that appears in an observation takes the
//! first tiling place, and `window-max-count` then minimizes the oldest one, not the newcomer.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

#[test]
fn a_new_window_leads_the_order_and_the_oldest_is_minimized() {
    let mut two = snapshot();
    two.windows = vec![
        window(1, SCREEN_A, off_plan_frame()),
        window(2, SCREEN_A, off_plan_frame()),
    ];
    let config = "layouts:\n  - tall\nnew-windows-to-main: true\nwindow-max-count: 2\n";
    let mut fx = fixture_with(config, Some(two.clone()));
    fx.tick();
    fx.shared.take();

    let mut three = two;
    three.windows.push(window(3, SCREEN_A, off_plan_frame()));
    *fx.shared.inventory.lock().unwrap() = Some(three);
    fx.tick();
    // The core applies the limit with the next command.
    fx.handle(tessera_app::wiring::Input::Command(
        tessera_core::commands::Command::SelectLayout(tessera_core::layout::LayoutId::Tall),
    ))
    .map(drop)
    .unwrap();

    let state = fx.session.state();
    let output = state.ordered_outputs()[0];
    let order: Vec<_> = state
        .area_members(state.workspace, output)
        .into_iter()
        .map(|id| id.raw())
        .collect();
    assert_eq!(order.first(), Some(&3), "the newcomer is the first window");
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "minimize:2"), "{log:?}");
    assert!(!log.iter().any(|entry| entry == "minimize:3"), "{log:?}");
}
