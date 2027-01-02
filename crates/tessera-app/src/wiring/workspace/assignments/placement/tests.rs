// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::collections::HashSet;
use std::time::{Duration, Instant};
use tessera_app_test_support::assert_eq;
use tessera_core::conciliation::ObservedWindow;
use tessera_core::geometry::Rect;
use tessera_core::rules::{DestinationMonitor, DestinationWorkspace, StableMonitor};

#[test]
fn a_rule_step_does_not_inherit_a_user_moves_receipt() {
    let (_dir, mut app) = crate::wiring::session_helpers::session_with_config("");
    let source = OutputId::new(0);
    let target = OutputId::new(1);
    let workspace = WorkspaceId::new(0);
    let id = WindowId::new(7);
    let frame = Rect::new(0, 0, 400, 600).unwrap();
    let goal = Rect::new(1000, 0, 400, 600).unwrap();
    app.state
        .set_work_area(source, Rect::new(0, 0, 1000, 800).unwrap());
    app.state
        .set_work_area(target, Rect::new(1000, 0, 1000, 800).unwrap());
    let mut window = Window::new(id, source, workspace);
    window.observed.frame = Some(frame);
    app.state.windows.insert(id, window.clone());
    let user = app
        .state
        .move_window_to_output(id, target, MoveOrigin::User)
        .unwrap();
    app.frames
        .conciliator
        .order_output_move(id, target, goal, user);
    let now = Instant::now();
    let observed = [ObservedWindow {
        window: id,
        frame,
        workspace,
        mapped: true,
        fullscreen: false,
    }];
    let first = app
        .frames
        .conciliator
        .reconcile(&observed, &HashSet::new(), now);
    let refused_user = first.corrections[0].movement().unwrap().clone();
    let destination = RuleDestination {
        workspace: DestinationWorkspace::Current,
        monitor: DestinationMonitor::Stable(StableMonitor::new("target", "Target").unwrap()),
    };
    let plan = RuleDestinationCapability {
        monitor: true,
        workspace: true,
    }
    .plan(
        &destination,
        RuleMonitorResolution::Connected(target),
        RuleWorkspaceReach::Available,
    );
    let outputs = app.state.outputs.clone();
    assert!(advance(
        &mut app,
        &window,
        &outputs,
        PendingDestination {
            plan,
            output: Some(target),
            order: None,
        }
    ));
    let automatic = app
        .frames
        .conciliator
        .reconcile(&observed, &HashSet::new(), now);
    let correction = automatic
        .corrections
        .first()
        .expect("the rule needs its own order budget");
    let owner = correction
        .movement()
        .expect("the rule order needs its own receipt")
        .clone();
    assert_eq!(owner.operation().origin(), MoveOrigin::Automatic);
    assert!(!app.frames.conciliator.withdraw_move(&refused_user));
    assert_eq!(advance_destination(&mut app, &window, &outputs), Some(true));
    let retried =
        app.frames
            .conciliator
            .reconcile(&observed, &HashSet::new(), now + Duration::from_secs(1));
    assert_eq!(retried.corrections[0].movement(), Some(&owner));
}
