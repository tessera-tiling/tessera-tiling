// SPDX-License-Identifier: GPL-3.0-or-later
//! Invariants for negative-coordinate, portrait/rotated work areas and
//! per-workspace layout memory.
//!
//! Covers:
//! - Maximized (the Monocle equivalent) gives every window the full area, including
//!   negative-coordinate and portrait (width < height) work areas.
//! - Per-workspace LayoutMemory keeps each workspace's layout independent.

use crate::layout::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::Command;
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};
use tessera_core::model::{OutputId, Session, WorkspaceId};

// ── helpers ──────────────────────────────────────────────────────────────────

fn tile(id: u64) -> WindowTile {
    WindowTile {
        window: WindowId::new(id),
    }
}

fn tiles(count: u64) -> Vec<WindowTile> {
    (1..=count).map(tile).collect()
}

fn default_options() -> LayoutOptions {
    LayoutOptions::default()
}

// ── negative-coordinate work area ────────────────────────────────────────────

fn negative_area() -> Rect {
    // Monitor at −3840,−1080, 1920×1080.
    Rect::new(-3840, -1080, 1920, 1080).expect("non-empty rect")
}

#[test]
fn maximized_covers_full_negative_coord_area_for_every_window() {
    let area = negative_area();
    let opts = default_options();
    let ws = tiles(3);
    let placements =
        compute_layout(LayoutId::Maximized, area, &ws, &opts).expect("Maximized must succeed");
    assert_eq!(placements.len(), 3);
    for p in &placements {
        assert_eq!(
            p.frame, area,
            "Maximized frame {:?} != work area {:?}",
            p.frame, area
        );
    }
}

// ── portrait / rotated work area ─────────────────────────────────────────────

fn portrait_area() -> Rect {
    // Width < height.
    Rect::new(0, 0, 1080, 1920).expect("non-empty rect")
}

#[test]
fn maximized_covers_full_portrait_area_for_every_window() {
    let area = portrait_area();
    let opts = default_options();
    let ws = tiles(2);
    let placements =
        compute_layout(LayoutId::Maximized, area, &ws, &opts).expect("Maximized must succeed");
    assert_eq!(placements.len(), 2);
    for p in &placements {
        assert_eq!(
            p.frame, area,
            "Maximized frame {:?} != portrait area {:?}",
            p.frame, area
        );
    }
}

// ── per-workspace layout memory ───────────────────────────────────────────────

const OUTPUT: OutputId = OutputId::new(0);

fn state_with_workspaces(count: u32) -> Session {
    let mut s = Session::default();
    s.set_work_area(OUTPUT, Rect::new(0, 0, 1920, 1080).unwrap());
    s.workspaces = (0..count)
        .map(|i| tessera_core::observed::Workspace {
            id: WorkspaceId::new(i),
            name: format!("{}", i + 1),
        })
        .collect();
    s.count_known = count > 0;
    s
}

fn select_workspace(state: &mut Session, ws: u32) {
    apply_command(state, Command::SelectWorkspace(WorkspaceId::new(ws))).unwrap();
}

fn select_layout(state: &mut Session, layout: LayoutId) {
    apply_command(state, Command::SelectLayout(layout)).unwrap();
}

#[test]
fn per_workspace_memory_is_the_default() {
    use tessera_core::LayoutMemory;
    assert_eq!(
        Session::default().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
}

#[test]
fn per_workspace_layout_memory_no_cross_contamination() {
    let mut state = state_with_workspaces(3);

    // Workspace 0 -> Wide
    select_layout(&mut state, LayoutId::Wide);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);

    // Workspace 1 -> TwoPane
    select_workspace(&mut state, 1);
    select_layout(&mut state, LayoutId::TwoPane);
    assert_eq!(state.effective(None).layout(), LayoutId::TwoPane);

    // Workspace 2 -> Row
    select_workspace(&mut state, 2);
    select_layout(&mut state, LayoutId::Row);
    assert_eq!(state.effective(None).layout(), LayoutId::Row);

    // Back to ws0
    select_workspace(&mut state, 0);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    // Back to ws1
    select_workspace(&mut state, 1);
    assert_eq!(state.effective(None).layout(), LayoutId::TwoPane);
    // Back to ws2
    select_workspace(&mut state, 2);
    assert_eq!(state.effective(None).layout(), LayoutId::Row);
}

#[test]
fn layout_change_on_one_workspace_does_not_affect_another() {
    let mut state = state_with_workspaces(2);
    // ws0 -> Column
    select_layout(&mut state, LayoutId::Column);
    // ws1 default (Tall)
    select_workspace(&mut state, 1);
    let ws1_initial = state.effective(None).layout();
    // Change ws0 again
    select_workspace(&mut state, 0);
    select_layout(&mut state, LayoutId::Grid);
    // ws1 should stay as initially observed
    select_workspace(&mut state, 1);
    assert_eq!(
        state.effective(None).layout(),
        ws1_initial,
        "ws1 layout changed when only ws0 was updated"
    );
}

#[test]
fn per_workspace_memory_survives_round_trip_switch() {
    let mut state = state_with_workspaces(2);
    select_layout(&mut state, LayoutId::Wide);
    // Switch away and back
    select_workspace(&mut state, 1);
    select_layout(&mut state, LayoutId::Column);
    select_workspace(&mut state, 0);
    assert_eq!(
        state.effective(None).layout(),
        LayoutId::Wide,
        "ws0 layout not restored after round‑trip"
    );
}
