// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout chosen for an area, or for one monitor of it, is the one its monitors show.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use std::collections::BTreeMap;
use std::time::Duration;
use tessera_app::wiring::App;
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::OutputLayout;
use tessera_core::{ArrangementMode, Command, OutputId, Session, WorkspaceId};
use tessera_ui::PreferencesChange;

fn per_output_layouts(state: &Session) -> BTreeMap<OutputId, OutputLayout> {
    state
        .ordered_outputs()
        .into_iter()
        .map(|output| {
            let e = state.layouts()[&state.layout_slot(Some(output))].clone();
            (
                output,
                OutputLayout {
                    layout: e.layout(),
                    options: e.options,
                },
            )
        })
        .collect()
}

/// With a layout for each monitor, the layout of a workspace is the one of all its monitors.
/// The main pane of each stays, and so do the layouts of the other workspaces.
#[test]
fn a_workspace_layout_edit_reaches_its_monitors_and_no_other_workspace() {
    let mut fx = fixture("");
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        Command::SelectLayout(LayoutId::Wide),
        Command::SetMainPaneRatio(0.7),
    ] {
        fx.handle(Input::Command(command)).map(drop).unwrap();
    }
    let on = |fx: &Fixture, workspace| {
        fx.session
            .state()
            .workspace_layout(WorkspaceId::new(workspace))
            .map(|saved| saved.per_output)
            .unwrap_or_default()
    };
    let before = on(&fx, 0);
    let pick = |fx: &mut Fixture, workspace, layout| {
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceLayout { workspace, layout },
        )
        .unwrap();
    };
    let with = |layout| {
        let mut expected = before.clone();
        expected.values_mut().for_each(|one| one.layout = layout);
        expected
    };

    pick(&mut fx, 0, LayoutId::Grid);
    assert_eq!(per_output_layouts(fx.session.state()), with(LayoutId::Grid));

    // A workspace that was never shown takes the choice on every monitor.
    pick(&mut fx, 1, LayoutId::Column);
    assert_eq!(
        on(&fx, 0),
        with(LayoutId::Grid),
        "workspace 0 is not touched"
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    let shown = per_output_layouts(fx.session.state());
    assert_eq!(shown.len(), 2);
    assert!(shown.values().all(|one| one.layout == LayoutId::Column));

    let restarted = reopen(&fx.config, &fx.shared);
    let kept = restarted
        .state()
        .workspace_layout(WorkspaceId::new(0))
        .expect("workspace 0 is remembered");
    assert!(
        kept.per_output
            .values()
            .all(|one| one.layout == LayoutId::Grid)
    );
}

/// While one layout covers every monitor, the hidden layouts of the monitors stay.
#[test]
fn a_workspace_layout_edit_in_the_shared_arrangement_keeps_the_monitor_layouts() {
    let mut fx = fixture("");
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        Command::SelectLayout(LayoutId::Wide),
    ] {
        fx.handle(Input::Command(command)).map(drop).unwrap();
    }
    let before = per_output_layouts(fx.session.state());
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::Shared,
    )))
    .map(drop)
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Grid,
        },
    )
    .unwrap();
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Grid);
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(per_output_layouts(fx.session.state()), before);
}

/// A monitor's layout on a workspace that is not shown is there when the workspace is, and the
/// other monitor keeps the layout of that workspace.
#[test]
fn a_monitor_layout_for_another_workspace_shows_once_the_workspace_does() {
    let mut fx = fixture("tessera-workspace-layouts:\n  \"1\": grid\n");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 1,
            output: "B".to_owned(),
            layout: LayoutId::Column,
        },
    )
    .unwrap();
    let layouts = |session: &App| {
        ["A", "B"].map(|name| {
            let output = output_id(session, name);
            session.state().layouts()[&session.state().layout_slot(Some(output))].layout()
        })
    };
    let first = layouts(&fx.session);
    assert_eq!(
        first[0], first[1],
        "the workspace on screen keeps its layout"
    );
    let mut restarted = reopen(&fx.config, &fx.shared);
    for session in [&mut fx.session, &mut restarted] {
        execute_confirmed(
            session,
            &fx.shared,
            Command::SelectWorkspace(WorkspaceId::new(1)),
        );
        assert_eq!(layouts(session), [LayoutId::Grid, LayoutId::Column]);
        execute_confirmed(
            session,
            &fx.shared,
            Command::SelectWorkspace(WorkspaceId::new(0)),
        );
    }
}

/// Each choice on the card puts the windows of both monitors where the same choice puts them
/// when the monitors share one layout.
#[test]
fn every_layout_of_an_area_arranges_the_windows_of_both_monitors() {
    let frames = |independent: bool, layout| {
        let mut desk = snapshot();
        for id in [4, 5] {
            desk.windows
                .push(window(id, SCREEN_B, rect(1100, 100, 600, 600)));
        }
        let mut fx = fixture_with(
            &format!("independent-layouts-per-output: {independent}\nlayouts: [tall]\n"),
            Some(desk),
        );
        fx.handle(Input::Tick).unwrap();
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceLayout {
                workspace: 0,
                layout,
            },
        )
        .unwrap();
        fx.handle(Input::Tick).unwrap();
        let inventory = fx.shared.inventory.lock().unwrap();
        let windows = &inventory.as_ref().unwrap().windows;
        windows.iter().map(|one| one.frame).collect::<Vec<_>>()
    };
    for layout in LayoutId::ALL {
        assert_eq!(frames(true, layout), frames(false, layout), "{layout:?}");
    }
    assert_ne!(frames(true, LayoutId::Wide), frames(true, LayoutId::Tall));
}
fn shared_column_frames(delay: Duration) -> BTreeMap<u64, tessera_core::geometry::Rect> {
    let mut desk = snapshot();
    for id in [4, 5] {
        desk.windows
            .push(window(id, SCREEN_B, rect(1100, 100, 600, 600)));
    }
    let mut fx = fixture_with(
        "independent-layouts-per-output: false\nlayouts: [tall]\n",
        Some(desk),
    );
    let clock = fx.manual_clock();
    fx.windows_went_back();
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(3), Duration::from_secs(1));
    let status = |app: &App| {
        let state = app.state();
        let window = state
            .window(tessera_core::layout::WindowId::new(3))
            .unwrap();
        (
            window.output().raw(),
            state.is_window_tiled(window),
            window.float_cause(),
        )
    };
    let initial = fx.tick();
    assert!(
        initial.iter().any(|entry| entry.starts_with("geometry:3:")),
        "{initial:?}"
    );
    let initial_status = status(&fx.session);
    let initial_window_three_output = fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .find(|window| window.window.raw() == 3)
        .unwrap()
        .output;
    assert_eq!(initial_window_three_output, Some(SCREEN_B));

    clock.advance(delay);
    if delay == Duration::from_millis(500) {
        let log = fx.tick();
        assert!(
            !log.iter().any(|entry| entry.starts_with("geometry:3:")),
            "pending backend deadline must suppress the first core retry: {log:?}"
        );
    }
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .remove(&WindowId::new(3));
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Column,
        },
    )
    .unwrap();
    let change_status = status(&fx.session);
    let frame = rect(1000, 0, 500, 800);
    {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let window = inventory
            .as_mut()
            .unwrap()
            .windows
            .iter_mut()
            .find(|window| window.window.raw() == 3)
            .unwrap();
        window.frame = frame;
        window.client = frame;
    }
    fx.push_event(tessera_backend::BackendEvent::GeometryReconciled(
        tessera_backend::GeometryOutcome::new(
            WindowId::new(3),
            frame,
            frame,
            tessera_backend::GeometryStatus::Applied,
        ),
    ));
    fx.tick();
    let final_status = status(&fx.session);
    assert!(
        fx.take_feedback()
            .iter()
            .all(|notice| !notice.contains("Could not place")),
        "delay={delay:?}"
    );
    let final_window_three_output = fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .find(|window| window.window.raw() == 3)
        .unwrap()
        .output;
    let session = fx.session.state();
    let output_b = session
        .ordered_outputs()
        .into_iter()
        .find(|&output| {
            session
                .output(output)
                .is_some_and(|one| one.frame == Some(rect(1000, 0, 1000, 800)))
        })
        .unwrap();
    let window_three = session
        .window(tessera_core::layout::WindowId::new(3))
        .unwrap();
    assert_eq!(window_three.output(), output_b, "delay={delay:?}");
    assert!(
        session.is_window_tiled(window_three),
        "delay={delay:?}, output={}, placement={:?}, float={:?}, initial={initial_status:?}, after_change={change_status:?}, final={final_status:?}",
        window_three.output().raw(),
        session.window_placement(window_three),
        window_three.float_cause(),
    );
    assert_eq!(final_window_three_output, Some(SCREEN_B));
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .map(|window| (window.window.raw(), window.frame))
        .collect()
}

#[test]
fn a_shared_column_includes_all_windows_without_a_settle_delay() {
    let expected = BTreeMap::from([
        (1, rect(0, 0, 500, 800)),
        (2, rect(500, 0, 500, 800)),
        (3, rect(1000, 0, 500, 800)),
        (4, rect(1500, 0, 250, 800)),
        (5, rect(1750, 0, 250, 800)),
    ]);
    assert_eq!(shared_column_frames(Duration::ZERO), expected);
}
fn pending_step_fixture() -> (Fixture, ManualClock, Rect, Rect) {
    let stepped = rect(0, 32, 1918, 1042);
    let requested = rect(0, 32, 1920, 1048);
    let inventory = single_output_snapshot(
        rect(0, 0, 1920, 1080),
        vec![window(1, SCREEN_A, stepped)],
        1,
    );
    let mut fx = fixture_with("layouts: [tall]\nscreen-padding-top: 32\n", Some(inventory));
    fx.windows_went_back();
    let clock = fx.manual_clock();
    fx.shared
        .pending_confirmation
        .lock()
        .unwrap()
        .insert(WindowId::new(1), Duration::from_secs(1));
    (fx, clock, requested, stepped)
}

fn answer_size_step(fx: &mut Fixture, requested: Rect, stepped: Rect) -> Vec<String> {
    fx.push_event(tessera_backend::BackendEvent::GeometryReconciled(
        tessera_backend::GeometryOutcome::new(
            tessera_backend::WindowId::new(1),
            requested,
            stepped,
            tessera_backend::GeometryStatus::Clamped,
        ),
    ));
    fx.tick()
}

#[test]
fn a_pending_step_answer_at_900ms_does_not_spend_a_retry() {
    let (mut fx, clock, requested, stepped) = pending_step_fixture();
    let first = fx.tick();
    assert!(
        first
            .iter()
            .any(|entry| entry == "geometry:1:0,32,1920x1048")
    );

    clock.advance(Duration::from_millis(500));
    let still_pending = fx.tick();
    assert!(
        !still_pending
            .iter()
            .any(|entry| entry.starts_with("geometry:")),
        "{still_pending:?}"
    );

    clock.advance(Duration::from_millis(400));
    let settled = answer_size_step(&mut fx, requested, stepped);
    assert!(
        !settled.iter().any(|entry| entry.starts_with("geometry:")),
        "{settled:?}"
    );
    let feedback = fx.take_feedback();
    assert!(
        feedback
            .iter()
            .all(|notice| !notice.contains("Could not place")),
        "{feedback:?}"
    );
    assert!(
        fx.session
            .state()
            .maximum_ceiling(WindowId::new(1))
            .is_unknown()
    );
}

#[test]
fn a_pending_step_answer_just_after_1s_does_not_report_the_order_lost() {
    let (mut fx, clock, requested, stepped) = pending_step_fixture();
    let first = fx.tick();
    assert!(
        first
            .iter()
            .any(|entry| entry == "geometry:1:0,32,1920x1048")
    );

    clock.advance(Duration::from_millis(500));
    let still_pending = fx.tick();
    assert!(
        !still_pending
            .iter()
            .any(|entry| entry.starts_with("geometry:")),
        "{still_pending:?}"
    );
    clock.advance(Duration::from_millis(501));

    let settled = answer_size_step(&mut fx, requested, stepped);
    assert!(
        !settled.iter().any(|entry| entry.starts_with("geometry:")),
        "{settled:?}"
    );
    let feedback = fx.take_feedback();
    assert!(
        feedback
            .iter()
            .all(|notice| !notice.contains("Could not place")),
        "{feedback:?}"
    );
    assert!(
        fx.session
            .state()
            .maximum_ceiling(WindowId::new(1))
            .is_unknown()
    );
}

#[test]
fn a_shared_column_includes_all_windows_after_delayed_frames() {
    let expected = BTreeMap::from([
        (1, rect(0, 0, 500, 800)),
        (2, rect(500, 0, 500, 800)),
        (3, rect(1000, 0, 500, 800)),
        (4, rect(1500, 0, 250, 800)),
        (5, rect(1750, 0, 250, 800)),
    ]);
    for delay in [
        Duration::ZERO,
        Duration::from_millis(500),
        Duration::from_secs(2),
        Duration::from_secs(3),
    ] {
        assert_eq!(shared_column_frames(delay), expected, "delay={delay:?}");
    }
}
#[test]
fn a_window_size_step_settles_the_cell_order_at_start_and_after_reopen() {
    use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus, SessionInvalidation};
    use tessera_core::SessionEpoch;
    use tessera_core::layout::WindowId;

    let stepped = rect(0, 32, 1918, 1042);
    let requested = rect(0, 32, 1920, 1048);
    let inventory = single_output_snapshot(
        rect(0, 0, 1920, 1080),
        vec![window(1, SCREEN_A, stepped)],
        1,
    );
    let make_fixture = || {
        let fx = fixture_with(
            "layouts: [tall]\nscreen-padding-top: 32\n",
            Some(inventory.clone()),
        );
        // The window falls back to its own size step after each frame.
        fx.every_window_goes_back();
        fx
    };
    let assert_settled = |fx: &mut Fixture| {
        fx.push_event(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(1),
            requested,
            stepped,
            GeometryStatus::Clamped,
        )));
        let log = fx.tick();
        assert!(
            !log.iter().any(|entry| entry.starts_with("geometry:")),
            "size-step answer did not settle: {log:?}"
        );
        assert!(
            fx.take_feedback()
                .iter()
                .all(|notice| !notice.contains("Could not place"))
        );
        assert!(
            fx.session
                .state()
                .maximum_ceiling(WindowId::new(1))
                .is_unknown()
        );
    };

    let mut first = make_fixture();
    let first_log = first.tick();
    assert!(
        first_log
            .iter()
            .any(|entry| entry == "geometry:1:0,32,1920x1048"),
        "{first_log:?}"
    );
    assert_settled(&mut first);

    let mut reopened = make_fixture();
    let initial = reopened.tick();
    assert!(
        initial
            .iter()
            .any(|entry| entry == "geometry:1:0,32,1920x1048"),
        "{initial:?}"
    );
    reopened.push_event(BackendEvent::SessionInvalidated {
        epoch: SessionEpoch::initial(),
        reason: SessionInvalidation::PermissionGranted,
    });
    assert!(
        reopened
            .tick()
            .iter()
            .all(|entry| !entry.starts_with("geometry:")),
        "invalidated backend must not use stale orders"
    );
    let resumed = reopened.tick();
    assert!(
        resumed
            .iter()
            .any(|entry| entry == "geometry:1:0,32,1920x1048"),
        "{resumed:?}"
    );
    assert_settled(&mut reopened);
}
