// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};
use tessera_core::model::{OutputId, Session, WorkspaceId};

use super::layout_fixtures::tiles;
use crate::native_layout::windows::window_on;

const MIN_RATIO: f64 = 0.05;
const MAX_RATIO: f64 = 0.95;
const OUTPUT: OutputId = OutputId::new(0);

fn area(width: u32, height: u32) -> Rect {
    Rect::new(-40, 12, width, height).expect("test area must be non-empty")
}

fn placements(ratio: f64) -> Vec<tessera_core::layout::Placement> {
    compute_layout(
        LayoutId::Tall,
        area(1000, 900),
        &tiles(4),
        &LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: ratio,
            margins: Insets::default(),
        },
    )
    .expect("valid extreme ratio must produce frames")
}

fn state_with_windows(count: u64) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, area(1000, 900));
    state.set_output_layout(OUTPUT, LayoutId::Tall);
    state.windows = (1..=count)
        .map(|id| {
            let w = window_on(id, OUTPUT, WorkspaceId::new(0));
            (w.id(), w)
        })
        .collect();
    state
}

#[test]
fn minimum_ratio_keeps_narrow_master_column_nonempty() {
    let placements = placements(MIN_RATIO);
    assert_eq!(placements[0].frame.width(), 50);
    assert_eq!(placements[0].frame.x(), -40);
    for placement in &placements[1..] {
        assert_eq!(placement.frame.width(), 950);
        assert_eq!(placement.frame.x(), 10);
    }
}

#[test]
fn maximum_ratio_keeps_dominant_master_and_narrow_secondary_column() {
    let placements = placements(MAX_RATIO);
    assert_eq!(placements[0].frame.width(), 950);
    assert_eq!(placements[0].frame.x(), -40);
    for placement in &placements[1..] {
        assert_eq!(placement.frame.width(), 50);
        assert_eq!(placement.frame.x(), 910);
    }
}

#[test]
fn secondary_windows_stack_inside_extreme_narrow_column_without_underflow() {
    let placements = placements(MAX_RATIO);
    let secondary = &placements[1..];
    assert_eq!(secondary.len(), 3);
    assert!(secondary.iter().all(|placement| {
        placement.frame.x() == 910
            && placement.frame.width() == 50
            && placement.frame.y() >= 12
            && u64::from(placement.frame.y() as u32) + u64::from(placement.frame.height()) <= 912
    }));
    let mut rows: Vec<_> = secondary
        .iter()
        .map(|placement| (placement.frame.y(), placement.frame.height()))
        .collect();
    rows.sort_unstable();
    assert_eq!(rows, vec![(12, 300), (312, 300), (612, 300)]);
}

#[test]
fn explicit_ratio_and_resize_commands_clamp_at_extremes() {
    let mut state = state_with_windows(2);
    apply_command(&mut state, Command::SetMainPaneRatio(0.0)).expect("set ratio");
    assert_eq!(state.effective(None).options.main_pane_ratio, MIN_RATIO);
    apply_command(&mut state, Command::ShrinkMain).expect("shrink at lower bound");
    assert_eq!(state.effective(None).options.main_pane_ratio, MIN_RATIO);

    apply_command(&mut state, Command::SetMainPaneRatio(1.0)).expect("set ratio");
    assert_eq!(state.effective(None).options.main_pane_ratio, MAX_RATIO);
    apply_command(&mut state, Command::ExpandMain).expect("expand at upper bound");
    assert_eq!(state.effective(None).options.main_pane_ratio, MAX_RATIO);
}
