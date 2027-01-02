// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn an_assigned_window_the_wm_does_not_move_is_retried_then_reported() {
    use tessera_core::conciliation::{Divergence, DivergenceKind};
    use tessera_core::model::WorkspaceId as CoreWorkspaceId;
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();

    let mut moves = count(&fx.tick(), "workspace:4:2");
    assert_eq!(moves, 1);
    moves += count(&fx.tick(), "workspace:4:2");
    assert_eq!(moves, 1, "the move waits for its deadline");
    clock.advance(RetryPolicy::default().settle_timeout);
    moves += count(&fx.tick(), "workspace:4:2");
    assert_eq!(moves, 2);

    clock.advance(RetryPolicy::default().settle_timeout);
    let given_up = Divergence {
        window: WindowId::new(4),
        kind: DivergenceKind::WrongWorkspace {
            expected: CoreWorkspaceId::new(2),
            observed: CoreWorkspaceId::new(0),
        },
        attempts: 2,
        exhausted: true,
    };
    for tick in 0..5 {
        moves += count(&fx.tick(), "workspace:4:");
        assert_eq!(moves, 2, "tick {tick}");
        assert!(
            fx.session
                .last_reconciliation()
                .divergences
                .contains(&given_up),
            "tick {tick}: {:?}",
            fx.session.last_reconciliation()
        );
        // Given up, the next observation decides where the window is again.
        if tick > 0 {
            assert_eq!(workspace_of_four(&fx), 0, "tick {tick}");
        }
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

/// No page told the user that the window stays, so the rule still gets its window there.
#[test]
fn a_refused_move_of_a_rule_is_sent_again() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    let refused = &fx.shared.faults.fail_workspace_move;
    *refused.lock().unwrap() = Some(WindowId::new(4));
    assert!(fx.handle(Input::Tick).is_err(), "the move is refused");
    assert_eq!(count(&fx.shared.take(), "workspace:4:2"), 1);
    assert_eq!(workspace_of_four(&fx), 2);

    *fx.shared.faults.fail_workspace_move.lock().unwrap() = None;
    clock.advance(RetryPolicy::default().settle_timeout);
    assert_eq!(count(&fx.tick(), "workspace:4:2"), 1);
}

#[test]
fn an_assigned_window_is_not_tiled_on_its_old_workspace_while_the_move_is_pending() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    let mut sent = fx.tick();
    assert_eq!(count(&sent, "workspace:4:2"), 1, "{sent:?}");
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout / 4);
        sent.extend(fx.tick());
        assert_eq!(workspace_of_four(&fx), 2);
    }
    assert_eq!(count(&sent, "geometry:4:"), 0, "{sent:?}");
    assert!(
        !fx.session
            .state()
            .placements_for_output(
                fx.session
                    .state()
                    .window(WindowId::new(4))
                    .unwrap()
                    .output()
            )
            .unwrap()
            .iter()
            .any(|placement| placement.window == WindowId::new(4))
    );
}

#[test]
fn a_window_the_user_moves_after_arrival_is_adopted() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    assert_eq!(count(&fx.tick(), "workspace:4:2"), 1);
    let mut arrived = arriving_tileable_snapshot();
    arrived.windows.last_mut().unwrap().membership = tessera_core::WorkspaceId::new(2).into();
    *fx.shared.inventory.lock().unwrap() = Some(arrived.clone());
    fx.tick();
    let last = fx.session.last_reconciliation();
    assert!(last.corrections.is_empty() && last.divergences.is_empty() && last.pending.is_empty());

    // The user takes it to workspace 1.
    arrived.windows.last_mut().unwrap().membership = tessera_core::WorkspaceId::new(1).into();
    *fx.shared.inventory.lock().unwrap() = Some(arrived);
    let mut sent = Vec::new();
    for _ in 0..4 {
        sent.extend(fx.tick());
        let reconciliation = fx.session.last_reconciliation();
        assert!(
            reconciliation
                .divergences
                .iter()
                .all(|divergence| divergence.window != WindowId::new(4)),
            "{reconciliation:?}"
        );
        assert!(!reconciliation.pending.contains(&WindowId::new(4)));
        assert_eq!(workspace_of_four(&fx), 1);
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
    assert_eq!(count(&sent, "workspace:4:"), 0, "{sent:?}");
}

#[test]
fn a_window_that_vanishes_mid_order_is_forgotten() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    // Window 5 has no rule: it only gets a frame order, still unsatisfied.
    let mut inventory = arriving_tileable_snapshot();
    inventory
        .windows
        .push(window(5, SCREEN_A, rect(20, 20, 600, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(5)));
    let sent = fx.tick();
    // Window 4 has a workspace order outstanding, window 5 a frame order.
    assert_eq!(count(&sent, "workspace:4:2"), 1, "{sent:?}");
    assert_eq!(count(&sent, "geometry:5:"), 1, "{sent:?}");

    // Both windows close before their orders are satisfied.
    inventory
        .windows
        .retain(|info| !matches!(info.window.raw(), 4 | 5));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    for window in [4, 5] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowDisappeared(WindowId::new(window)));
    }
    let mut after = fx.tick();
    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        after.extend(fx.tick());
    }

    // The orders died with the windows: nothing is sent, and no `Missing`
    // divergence or awaited request lingers for them.
    assert_eq!(count(&after, "workspace:4:"), 0, "{after:?}");
    assert_eq!(count(&after, "geometry:4:"), 0, "{after:?}");
    assert_eq!(count(&after, "geometry:5:"), 0, "{after:?}");
    assert!(fx.session.state().window(WindowId::new(4)).is_none());
    assert!(fx.session.state().window(WindowId::new(5)).is_none());
    let reconciliation = fx.session.last_reconciliation();
    assert_eq!(reconciliation.divergences, vec![]);
    assert_eq!(reconciliation.pending, vec![]);
    assert!(
        reconciliation.corrections.is_empty()
            && reconciliation.divergences.is_empty()
            && reconciliation.pending.is_empty(),
        "{reconciliation:?}"
    );
}
