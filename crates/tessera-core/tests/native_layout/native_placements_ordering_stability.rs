// SPDX-License-Identifier: GPL-3.0-or-later
//! Placement ordering: slots follow the input window order and stay stable.

use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, LayoutOptions, Placement, WindowId, WindowTile, compute_layout,
};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT: OutputId = OutputId::new(0);
const WORKSPACE: WorkspaceId = WorkspaceId::new(0);

fn area() -> Rect {
    Rect::new(0, 0, 1600, 900).expect("test area must be non-empty")
}

fn tiles(ids: &[u64]) -> Vec<WindowTile> {
    ids.iter()
        .map(|raw| WindowTile {
            window: WindowId::new(*raw),
        })
        .collect()
}

fn snapshot(id: u64) -> Window {
    let mut w = Window::new(WindowId::new(id), OUTPUT, WORKSPACE);
    w.observed.client = Rect::new(0, 0, 400, 300);
    w
}

fn tiling_layouts() -> impl Iterator<Item = LayoutId> {
    LayoutId::ALL
        .into_iter()
        .filter(|layout| *layout != LayoutId::Floating)
}

fn placements(layout: LayoutId, ids: &[u64]) -> Vec<Placement> {
    compute_layout(layout, area(), &tiles(ids), &LayoutOptions::default())
        .expect("layout computation should succeed")
}

fn placement_ids(placements: &[Placement]) -> Vec<u64> {
    placements
        .iter()
        .map(|placement| placement.window.raw())
        .collect()
}

fn slot_of(placements: &[Placement], id: u64) -> usize {
    placements
        .iter()
        .position(|placement| placement.window == WindowId::new(id))
        .expect("window must own exactly one placement slot")
}

/// Placements carry the input windows in input order, index by index, for every
/// layout, list size and order, both straight from `compute_layout` and through
/// the model. The floating layout emits no tiled placement.
#[test]
fn placements_follow_the_input_window_order() {
    let orders: [&[u64]; 6] = [
        &[],
        &[1000],
        &[3, 1, 2],
        &[9, 8, 7, 6, 5],
        &[42, 7, 999, 13],
        &[1000, 2000, 3000, 4000, 5000, 6000, 7000, 8000],
    ];
    for layout in LayoutId::ALL {
        for order in orders {
            let expected = if layout == LayoutId::Floating {
                Vec::new()
            } else {
                order.to_vec()
            };
            let computed = placements(layout, order);
            assert_eq!(
                placement_ids(&computed),
                expected,
                "layout {layout:?} must keep the input window order for {order:?}"
            );

            if order.is_empty() {
                continue;
            }
            let mut state = Session::default();
            state.set_work_area(OUTPUT, area());
            state.workspace = WORKSPACE;
            state.windows = order
                .iter()
                .map(|id| {
                    let w = snapshot(*id);
                    (w.id(), w)
                })
                .collect();
            state.areas.entry((WORKSPACE, OUTPUT)).or_default().rank =
                order.iter().map(|id| WindowId::new(*id)).collect();
            state.set_output_layout(OUTPUT, layout);
            let from_state = state
                .placements_for_output(OUTPUT)
                .expect("placements must be available for a known output");
            assert_eq!(
                placement_ids(&from_state),
                expected,
                "layout {layout:?} model placements must follow the snapshot order {order:?}"
            );
        }
    }
}

/// Reordering the window list moves every window to the slot that the new
/// index gives it, while the slot geometry itself stays tied to the index.
#[test]
fn reordering_the_window_list_reassigns_the_placement_slots() {
    let order = [11_u64, 22, 33, 44];
    let reordered = [33_u64, 11, 44, 22];

    for layout in tiling_layouts() {
        let original = placements(layout, &order);
        let permuted = placements(layout, &reordered);

        assert_eq!(
            permuted.len(),
            original.len(),
            "layout {layout:?} must keep the placement count while the order changes"
        );
        for (slot, (before, after)) in original.iter().zip(permuted.iter()).enumerate() {
            assert_eq!(
                after.frame, before.frame,
                "layout {layout:?} slot {slot} geometry must not depend on the window identity"
            );
        }
        for id in order {
            assert_ne!(
                slot_of(&permuted, id),
                slot_of(&original, id),
                "layout {layout:?} window {id} must move to the slot of its new index"
            );
        }
        assert_eq!(slot_of(&permuted, 33), 0);
        assert_eq!(slot_of(&permuted, 11), 1);
        assert_eq!(slot_of(&permuted, 44), 2);
        assert_eq!(slot_of(&permuted, 22), 3);
    }
}
