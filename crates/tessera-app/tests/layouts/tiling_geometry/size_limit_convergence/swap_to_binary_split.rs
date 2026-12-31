// SPDX-License-Identifier: GPL-3.0-or-later
//! An offer that leaves another layout for Binary split.

use tessera_app::wiring::preferences_model;
use tessera_backend::BackendEvent;
use tessera_core::layout::LayoutId;

use super::readmission::{desk, edit};
use super::*;

/// The windows were observed under Wide, so no Binary split tree is stored before the offer.
#[test]
fn swap_offer_accepted_into_binary_split_survives_the_next_observation() {
    let mut inventory = desk();
    inventory.windows.retain(|window| window.window.raw() <= 4);
    let mut fx = fixture_with(
        "per-workspace-layouts: false\nlayouts: [bsp, tall]\nindependent-layouts-per-output: true\ntessera-output-layouts: { A: wide, B: row }\n",
        Some(inventory),
    );
    // Under Wide, windows 1 and 3 do not fit side by side below window 2.
    for (id, width) in [(1, 700), (2, 300), (3, 600)] {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            WindowMetadata {
                minimum_size: Some(MinimumClientSize { width, height: 300 }),
                ..WindowMetadata::default()
            },
        );
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    let arrangement = |fx: &Fixture| {
        let state = fx.session.state();
        let windows = state.tiled_window_ids(a).into_iter().map(WindowId::raw);
        (
            state.effective(Some(a)).layout(),
            windows.collect::<Vec<_>>(),
        )
    };
    assert_eq!(arrangement(&fx), (LayoutId::Wide, vec![1, 2, 3]));
    let swap = Command::SwapWindows {
        left: WindowId::new(2),
        right: WindowId::new(1),
    };
    assert!(fx.handle(Input::Command(swap)).is_err());
    settle(&mut fx);
    let id = preferences_model(&fx.session).swap_offer.unwrap().id;

    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);

    assert_eq!(arrangement(&fx), (LayoutId::Bsp, vec![2, 1, 3]));
    let undo = preferences_model(&fx.session).swap_undo;
    assert_eq!(undo.map(|undo| undo.id), Some(id), "the swap is confirmed");
}

/// The stored tree of Binary split lacks a window that opened under Tall.
#[test]
fn swap_offer_accepted_into_binary_split_exchanges_a_window_its_tree_lacks() {
    const OPENED: u64 = 8;
    let mut inventory = desk();
    inventory.windows.retain(|window| window.window.raw() <= 4);
    let mut fx = fixture_with(
        "per-workspace-layouts: false\nlayouts: [bsp, tall]\nindependent-layouts-per-output: true\ntessera-output-layouts: { A: bsp, B: row }\n",
        Some(inventory),
    );
    // Windows 1 and 3 do not fit in one column, and windows 1, 2 and 3 not in one row.
    for (id, width, height) in [
        (1, 300, 500),
        (2, 700, 200),
        (3, 300, 350),
        (OPENED, 400, 200),
    ] {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            WindowMetadata {
                minimum_size: Some(MinimumClientSize { width, height }),
                ..WindowMetadata::default()
            },
        );
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    let placed = |fx: &Fixture| {
        let state = fx.session.state();
        let placements = state.placements_for_output(a).unwrap();
        (
            state.effective(Some(a)).layout(),
            placements
                .into_iter()
                .map(|placement| placement.window.raw())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(placed(&fx), (LayoutId::Bsp, vec![1, 2, 3]));
    fx.handle(Input::Command(Command::SelectLayout(LayoutId::Tall)))
        .unwrap();
    edit(&fx, |inventory| {
        inventory
            .windows
            .push(window(OPENED, SCREEN_A, rect(100, 100, 640, 700)))
    });
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(OPENED)));
    settle(&mut fx);
    assert_eq!(placed(&fx), (LayoutId::Tall, vec![1, 2, 3, OPENED]));
    let swap = Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(OPENED),
    };
    assert!(fx.handle(Input::Command(swap)).is_err());
    settle(&mut fx);
    let id = preferences_model(&fx.session).swap_offer.unwrap().id;

    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);

    assert_eq!(placed(&fx), (LayoutId::Bsp, vec![OPENED, 2, 3, 1]));
    let undo = preferences_model(&fx.session).swap_undo;
    assert_eq!(undo.map(|undo| undo.id), Some(id), "the swap is confirmed");
}
