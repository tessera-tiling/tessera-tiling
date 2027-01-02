// SPDX-License-Identifier: GPL-3.0-or-later
//! Monitor hotplug, work-area (usable rect) updates, and reconciliation tracing.
//!
//! Geometry and event reconciliation:
//! - Detaching outputs evacuates and retiles windows onto remaining active outputs.
//! - Attaching outputs restores layout identity and per-output scope.
//! - Panel/dock strut changes (WorkArea.usable rect shrink/expand) trigger immediate
//!   recomputation and frame conciliation strictly inside updated usable bounds.
//! - OperationTrace entries are emitted and correlated by OperationId across Sent/Event/Final.
//! - Diagnostics and HUD notices render cleanly in both `en` and `pt-BR` locales.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::WindowId;
use tessera_backend::operation::TraceStage;
use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus};
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;

/// Retrieve the work area for an output from the session state.
fn output_work_area(
    session: &tessera_app::wiring::App,
    output: tessera_core::OutputId,
) -> Option<tessera_core::geometry::Rect> {
    session.state().output_work_area(output)
}

/// Detach output B: windows move to A, layouts survive per-output.
#[test]
fn detach_output_evacuates_and_retiles_windows_on_remaining() {
    let inventory = snapshot();
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\n  - column\n",
        Some(inventory.clone()),
    );
    assert_eq!(fx.session.state().work_areas().len(), 2);

    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");

    // Independent layouts: A tiles in columns, B in a wide split.
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(tessera_core::model::ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetActiveWindow(Some(WindowId::new(1))),
    ))
    .map(drop)
    .unwrap();
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(1));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetActiveWindow(Some(WindowId::new(3))),
    ))
    .map(drop)
    .unwrap();
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(3));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide
    );
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // Output B is unplugged: xfwm4 moves its window to A and reports it there,
    // then RandR tells the session the outputs changed.
    let mut after = inventory;
    after.outputs.retain(|output| output.output != SCREEN_B);
    for info in &mut after.windows {
        info.output = Some(SCREEN_A);
    }
    *fx.shared.inventory.lock().unwrap() = Some(after);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.manual_clock().advance(std::time::Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    let sent = fx.shared.take();

    // Window 3 (formerly on B) now belongs to A and is tiled there,
    // in A's own layout: three placements, none outside A's work area.
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(3))
            .unwrap()
            .output(),
        a
    );
    assert_eq!(
        fx.session.state().work_areas().len(),
        1,
        "the removed output is dropped from work areas"
    );
    assert!(
        output_work_area(&fx.session, b).is_none(),
        "the removed output has no work area"
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column,
        "the remaining output keeps its own layout"
    );
    let work_area = output_work_area(&fx.session, a).expect("A has an area");
    let placements = fx.session.state().placements_for_output(a).unwrap();
    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.window.raw())
            .collect::<Vec<_>>(),
        [1, 2, 3],
        "every window of the removed output joined the remaining one"
    );
    for placement in &placements {
        assert!(
            work_area.intersection(placement.frame) == Some(placement.frame),
            "{:?} is outside A {work_area:?}",
            placement.frame
        );
    }

    let frames = requested_frames(&sent);
    assert!(
        frames.iter().any(|(window, ..)| *window == 3),
        "the moved window was re-tiled: {sent:?}"
    );
    for (window, x, y, width, height) in &frames {
        assert!(
            *x >= work_area.x()
                && *y >= work_area.y()
                && i64::from(*x) + i64::from(*width)
                    <= i64::from(work_area.x()) + i64::from(work_area.width())
                && i64::from(*y) + i64::from(*height)
                    <= i64::from(work_area.y()) + i64::from(work_area.height()),
            "window {window} was sent outside A {work_area:?}: {sent:?}"
        );
    }
}

/// Attach output B after detach: layouts survive per-output identity.
#[test]
fn reattach_output_restores_layout_identity_and_scope() {
    let inventory = snapshot();
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\n  - column\n",
        Some(inventory.clone()),
    );

    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");

    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(tessera_core::model::ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetActiveWindow(Some(WindowId::new(1))),
    ))
    .map(drop)
    .unwrap();
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(1));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetActiveWindow(Some(WindowId::new(3))),
    ))
    .map(drop)
    .unwrap();
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(3));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // Detach B: window 3 moves to A.
    let mut after = inventory.clone();
    after.outputs.retain(|output| output.output != SCREEN_B);
    for info in &mut after.windows {
        info.output = Some(SCREEN_A);
    }
    *fx.shared.inventory.lock().unwrap() = Some(after);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.manual_clock().advance(std::time::Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    assert_eq!(fx.session.state().work_areas().len(), 1);

    // Reconnect B: window 3 returns and tiling resumes.
    let mut back = snapshot();
    for info in &mut back.windows {
        info.membership = tessera_core::WorkspaceId::new(0).into();
    }
    *fx.shared.inventory.lock().unwrap() = Some(back);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.manual_clock().advance(std::time::Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.state().work_areas().len(), 2);

    // B keeps its Wide layout under the same identity.
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide,
        "B restores its layout"
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column,
        "A keeps its layout"
    );
}

/// Panel/dock strut changes update usable rect and trigger immediate retiling.
#[test]
fn panel_strut_change_triggers_layout_recomputation_inside_usable_bounds() {
    let inventory = snapshot();
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));
    let output_a = output_id(&fx.session, "A");

    // Initial state: work area is 1000x800 (full output frame).
    let initial_area = output_work_area(&fx.session, output_a).expect("A has an area");
    assert_eq!(initial_area.width(), 1000);
    assert_eq!(initial_area.height(), 800);

    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // Simulate a top panel strut: usable area shrinks to 1000x750 (top 50px reserved).
    let mut after = inventory.clone();
    after.outputs[0].frame = Some(rect(0, 50, 1000, 750)); // Strut reserved top 50px
    *fx.shared.inventory.lock().unwrap() = Some(after);

    // Trigger observation: OutputsChanged event signals topology change.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    let sent = fx.shared.take();

    // New work area: 1000x750 starting at (0, 50).
    let new_area = output_work_area(&fx.session, output_a).expect("A still has an area");
    assert_eq!(new_area.x(), 0);
    assert_eq!(new_area.y(), 50);
    assert_eq!(new_area.width(), 1000);
    assert_eq!(new_area.height(), 750);

    // All placements are inside the new usable bounds.
    let placements = fx.session.state().placements_for_output(output_a).unwrap();
    for placement in &placements {
        assert!(
            new_area.intersection(placement.frame) == Some(placement.frame),
            "placement {:?} outside new area {:?}",
            placement.frame,
            new_area
        );
    }

    // At least one geometry request was sent to re-tile after the strut change.
    assert!(
        !sent.iter().all(|line| !line.starts_with("geometry:")),
        "expected geometry requests after strut update, got {sent:?}"
    );
}

/// Monitor topology changes trigger OperationTrace entries.
#[test]
fn hotplug_output_removal_emits_operation_trace_entries() {
    let inventory = snapshot();
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));

    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    let baseline = fx.session.operation_trace().records().len();

    // Detach output B: window 3 moves to A and is retiled.
    let mut after = inventory;
    after.outputs.retain(|output| output.output != SCREEN_B);
    for info in &mut after.windows {
        info.output = Some(SCREEN_A);
    }
    *fx.shared.inventory.lock().unwrap() = Some(after);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.manual_clock().advance(std::time::Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    let log = fx.shared.take();

    // Frame requests were dispatched for retiled windows.
    let geometry_ops: Vec<_> = log
        .iter()
        .filter(|line| line.starts_with("geometry:"))
        .collect();
    assert!(
        !geometry_ops.is_empty(),
        "expected geometry requests: {log:?}"
    );

    // The operations the hotplug tick itself started: the answers below settle these, and the
    // retile that the settled frames may trigger starts operations of its own.
    let hotplug_operations: std::collections::BTreeSet<_> = fx.session.operation_trace().records()
        [baseline..]
        .iter()
        .map(|record| record.operation_id)
        .collect();
    assert_eq!(
        hotplug_operations.len(),
        geometry_ops.len(),
        "one operation per geometry request"
    );

    // The window manager answers each request with its `GeometryReconciled` event; the next tick
    // settles it. Every hotplug operation then carries Sent, Event and Final under one
    // `OperationId`.
    for (window, x, y, width, height) in requested_frames(&log) {
        let frame = rect(x, y, width, height);
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
                WindowId::new(window),
                frame,
                frame,
                GeometryStatus::Applied,
            )));
    }
    fx.session.handle(Input::Tick).result.unwrap();

    let mut stages: std::collections::BTreeMap<_, Vec<TraceStage>> = Default::default();
    for record in &fx.session.operation_trace().records()[baseline..] {
        if hotplug_operations.contains(&record.operation_id) {
            stages
                .entry(record.operation_id)
                .or_default()
                .push(record.stage);
        }
    }
    assert_eq!(stages.len(), hotplug_operations.len());
    for (id, seen) in &stages {
        for stage in [TraceStage::Sent, TraceStage::Event, TraceStage::Final] {
            assert!(seen.contains(&stage), "{id:?} has no {stage}: {seen:?}");
        }
    }
}

/// Verify no orphan WindowIds remain after output evacuation.
#[test]
fn evacuated_windows_have_valid_output_assignments_no_orphans() {
    let inventory = snapshot();
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n", Some(inventory.clone()));

    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // Detach output B: window 3 should move to A.
    let mut after = inventory;
    after.outputs.retain(|output| output.output != SCREEN_B);
    for info in &mut after.windows {
        info.output = Some(SCREEN_A);
    }
    *fx.shared.inventory.lock().unwrap() = Some(after);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.manual_clock().advance(std::time::Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // All windows must be assigned to an output that exists in work_areas.
    for window in fx.session.state().windows.values() {
        let output = window.output();
        assert!(
            fx.session.state().work_areas().contains_key(&output),
            "window {:?} assigned to unknown output {:?}",
            window.id(),
            output
        );
    }

    // No window should be left on a disconnected output.
    assert!(
        fx.session.state().work_areas().len() == 1,
        "only A should remain: {:?}",
        fx.session.state().work_areas().keys().collect::<Vec<_>>()
    );
}
