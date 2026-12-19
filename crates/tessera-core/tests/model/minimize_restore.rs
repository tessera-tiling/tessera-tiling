// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimizing a window takes it out of the tiling and restoring it puts it
//! back in its slot: the placements the layout computes for the windows left.

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, Placement, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Observed;
use tessera_core::observed::Window;

use crate::model::rects::rect;

const OUTPUT: OutputId = OutputId::new(0);

fn two_windows() -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, rect(0, 0, 1000, 800));
    state.set_output_layout(OutputId::new(0), LayoutId::Tall);
    state.windows.extend((1..=2).map(|id| {
        let mut w = Window::new(WindowId::new(id), OUTPUT, WorkspaceId::new(0));
        w.observed.client = Rect::new(0, 0, 100, 100);
        (w.id(), w)
    }));
    state
}

fn placements(state: &Session) -> Vec<Placement> {
    state.placements_for_output(OUTPUT).unwrap()
}

fn set_minimized(state: &mut Session, id: u64, minimized: bool) {
    state
        .window_mut(WindowId::new(id))
        .unwrap()
        .observed
        .minimized = Observed::Known(minimized);
}

fn placement(id: u64, frame: Rect) -> Placement {
    Placement {
        window: WindowId::new(id),
        frame,
    }
}

#[test]
fn minimizing_the_master_promotes_the_stack_and_restoring_keeps_the_order() {
    let mut state = two_windows();
    let original = placements(&state);
    assert_eq!(
        original,
        [
            placement(1, rect(0, 0, 500, 800)),
            placement(2, rect(500, 0, 500, 800))
        ]
    );

    set_minimized(&mut state, 1, true);
    assert_eq!(placements(&state), [placement(2, rect(0, 0, 1000, 800))]);
    assert_eq!(state.managed_window_count(), 1);

    set_minimized(&mut state, 1, false);
    assert_eq!(placements(&state), original);
    assert_eq!(state.managed_window_count(), 2);
}

#[test]
fn minimizing_every_window_on_the_output_empties_the_tiling() {
    let mut state = two_windows();
    set_minimized(&mut state, 1, true);
    set_minimized(&mut state, 2, true);
    assert!(placements(&state).is_empty());
    assert_eq!(state.managed_window_count(), 0);

    set_minimized(&mut state, 2, false);
    assert_eq!(placements(&state), [placement(2, rect(0, 0, 1000, 800))]);
    assert_eq!(state.managed_window_count(), 1);
}
