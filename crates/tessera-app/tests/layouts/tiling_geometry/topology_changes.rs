// SPDX-License-Identifier: GPL-3.0-or-later
//! Output hotplug and desktop-count changes in a headless session.
//!
//! After xfwm4 loses an output and reports its windows on the remaining
//! one, the session re-tiles them inside that output's work area and keeps
//! each output's own layout. `_NET_NUMBER_OF_DESKTOPS` changes reach the
//! session as `WorkspaceChanged`, the workspace count follows the window
//! manager in both directions, the per-output layouts survive, and Tessera
//! never asks the window manager for a desktop.

#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_backend::{BackendEvent, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_core::model::ArrangementMode;

#[test]
fn a_window_of_a_removed_output_is_retiled_on_the_remaining_one() {
    let inventory = snapshot();
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\n  - column\n",
        Some(inventory.clone()),
    );
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert_eq!(fx.session.state().work_areas().len(), 2);

    // Independent layouts: A tiles in columns, B in a wide split.
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SetActiveWindow(Some(WindowId::new(1))),
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SetActiveWindow(Some(WindowId::new(3))),
    );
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

    // Output B is unplugged. xfwm4 moves its window to A and reports it there,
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

    // The window the removed output held now belongs to A and is tiled there,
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
        fx.session.state().output_work_area(b).is_none(),
        "the removed output has no work area"
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column,
        "the remaining output keeps its own layout"
    );
    let work_area = fx
        .session
        .state()
        .output_work_area(a)
        .expect("A has an area");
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

    // Reconnecting B restores the layout it had, under the same identity.
    let mut back = snapshot();
    for info in &mut back.windows {
        info.membership = WorkspaceId::new(0).into();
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
    let a_again = output_id(&fx.session, "A");
    let b_again = output_id(&fx.session, "B");
    assert_eq!(a_again, a, "A keeps its identity across the hotplug");
    assert_eq!(b_again, b, "B keeps its identity across the hotplug");
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column
    );
}

#[test]
fn the_desktop_count_follows_the_window_manager_in_both_directions() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\n  - column\n");
    let a = output_id(&fx.session, "A");
    assert_eq!(fx.session.state().workspace_count(), Some(3));

    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SetActiveWindow(Some(WindowId::new(1))),
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    let per_output = per_output_layouts(fx.session.state());
    assert_eq!(per_output[&a].layout, LayoutId::Column);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // The user adds two desktops in XFCE: `_NET_NUMBER_OF_DESKTOPS` 3 -> 5 and
    // the backend reports the change as a workspace event.
    let mut grown = snapshot();
    grown.workspaces = (0..5).map(WorkspaceId::new).collect();
    grown.workspace_names = (1..=5).map(|index| index.to_string()).collect();
    *fx.shared.inventory.lock().unwrap() = Some(grown);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(0)));
    fx.session.handle(Input::Tick).result.unwrap();
    let sent = fx.shared.take();

    assert_eq!(
        fx.session.state().workspace_count(),
        Some(5),
        "the count follows the window manager"
    );
    assert_eq!(
        per_output_layouts(fx.session.state()),
        per_output,
        "the per-output layouts survive the count change"
    );
    assert!(
        !sent
            .iter()
            .any(|line| line.starts_with("activate:") || line.starts_with("workspace:")),
        "Tessera asked for a desktop of its own: {sent:?}"
    );

    // The user removes them again: 5 -> 2. The window manager keeps the
    // windows of the dropped desktops on desktop 0.
    let mut shrunk = snapshot();
    shrunk.workspaces = (0..2).map(WorkspaceId::new).collect();
    shrunk.workspace_names = vec!["1".into(), "2".into()];
    for info in &mut shrunk.windows {
        info.membership = WorkspaceId::new(0).into();
    }
    *fx.shared.inventory.lock().unwrap() = Some(shrunk);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(0)));
    fx.session.handle(Input::Tick).result.unwrap();
    let sent = fx.shared.take();

    assert_eq!(
        fx.session.state().workspace_count(),
        Some(2),
        "a removed desktop stops existing for the session"
    );
    assert_eq!(
        per_output_layouts(fx.session.state()),
        per_output,
        "the per-output layouts survive the desktop removal"
    );
    assert_eq!(fx.session.state().workspace, WorkspaceId::new(0));
    assert!(
        !sent
            .iter()
            .any(|line| line.starts_with("activate:") || line.starts_with("workspace:")),
        "Tessera created a desktop while XFCE removed them: {sent:?}"
    );
}

#[test]
fn adding_a_monitor_redistributes_windows_and_removal_returns_them() {
    // Start with single monitor: Output A.
    let mut initial = snapshot();
    initial.outputs.retain(|output| output.output == SCREEN_A);
    for info in &mut initial.windows {
        info.output = Some(SCREEN_A);
    }
    let mut fx = fixture_with("layouts:\n  - tall\n  - wide\n  - column\n", Some(initial));
    let a = output_id(&fx.session, "A");
    assert_eq!(fx.session.state().work_areas().len(), 1);
    assert_eq!(
        fx.session.state().placements_for_output(a).unwrap().len(),
        3
    );
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // Hotplug monitor B: Output B is added.
    let with_b = snapshot();
    // Window 3 is assigned to the newly plugged monitor B by backend or window manager.
    *fx.shared.inventory.lock().unwrap() = Some(with_b);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();

    let b = output_id(&fx.session, "B");
    assert_eq!(
        fx.session.state().work_areas().len(),
        2,
        "both monitors have active work areas"
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(3))
            .unwrap()
            .output(),
        b,
        "window 3 is placed on new monitor B"
    );
    let placements_a = fx.session.state().placements_for_output(a).unwrap();
    let placements_b = fx.session.state().placements_for_output(b).unwrap();
    assert_eq!(
        placements_a
            .iter()
            .map(|p| p.window.raw())
            .collect::<Vec<_>>(),
        [1, 2],
        "monitor A retains windows 1 and 2"
    );
    assert_eq!(
        placements_b
            .iter()
            .map(|p| p.window.raw())
            .collect::<Vec<_>>(),
        [3],
        "monitor B receives window 3"
    );
    let work_area_b = fx.session.state().output_work_area(b).unwrap();
    for placement in &placements_b {
        assert!(work_area_b.intersection(placement.frame) == Some(placement.frame));
    }

    // Now hotunplug monitor B again: monitor B is removed.
    let mut without_b = snapshot();
    without_b.outputs.retain(|output| output.output != SCREEN_B);
    *fx.shared.inventory.lock().unwrap() = Some(without_b);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();

    // Output B is pruned from work areas.
    assert_eq!(fx.session.state().work_areas().len(), 1);
    assert!(fx.session.state().output_work_area(b).is_none());

    // Window 3 automatically returns to monitor A.
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(3))
            .unwrap()
            .output(),
        a,
        "window 3 returned to monitor A after monitor B disconnected"
    );
    let consolidated = fx.session.state().placements_for_output(a).unwrap();
    assert_eq!(
        consolidated
            .iter()
            .map(|p| p.window.raw())
            .collect::<Vec<_>>(),
        [1, 2, 3],
        "all three windows are consolidated on remaining monitor A"
    );
}
