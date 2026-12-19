// SPDX-License-Identifier: GPL-3.0-or-later
use std::thread;

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, Placement, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

fn snapshot(id: u64) -> Window {
    let mut w = Window::new(WindowId::new(id), OutputId::new(0), WorkspaceId::new(0));
    w.observed.frame = Some(Rect::new(30 + id as i32, 40, 500, 360).expect("non-empty frame"));
    w.observed.identity.instance = format!("app-{id}").into();
    w.observed.identity.class = format!("App{id}").into();
    w.observed.client = Rect::new(0, 0, 500, 360);
    w
}

fn state_with_windows(windows: &[Window]) -> Session {
    let mut state = Session::default();
    state.set_work_area(
        OutputId::new(0),
        Rect::new(0, 0, 1200, 800).expect("non-empty work area"),
    );
    state.set_output_layout(OutputId::new(0), LayoutId::Tall);
    state.windows = windows.iter().cloned().map(|w| (w.id(), w)).collect();
    state
}

#[test]
fn placement_query_borrows_state_and_preserves_all_snapshot_fields() {
    let state = state_with_windows(&[snapshot(11), snapshot(22), snapshot(33)]);
    let before = state.windows.clone();
    let placements = state
        .placements_for_output(OutputId::new(0))
        .expect("placement query should succeed");

    assert_eq!(placements.len(), before.len());
    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.window)
            .collect::<Vec<_>>(),
        before.keys().copied().collect::<Vec<_>>()
    );
    assert_eq!(state.windows, before);
    assert!(placements.iter().any(|placement| {
        before.values().any(|window| {
            window.id() == placement.window && window.observed.frame != Some(placement.frame)
        })
    }));
}

#[test]
fn concurrent_queries_on_same_shared_state_return_identical_placements() {
    let state = state_with_windows(&[snapshot(11), snapshot(22), snapshot(33), snapshot(44)]);
    let expected = state
        .placements_for_output(OutputId::new(0))
        .expect("placement query should succeed");
    thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| state.placements_for_output(OutputId::new(0))))
            .collect();

        for worker in threads {
            let actual: Vec<Placement> = worker
                .join()
                .expect("query thread should finish")
                .expect("placement query should succeed");
            assert_eq!(actual, expected);
        }
    });
}
