// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_throw_the_wm_ignores_is_retried_then_reported() {
    use tessera_core::conciliation::{Divergence, DivergenceKind};
    use tessera_core::model::WorkspaceId as CoreWorkspaceId;
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    let mut sent = throw_window_one_to_workspace_two(&mut fx);
    // The move goes out before the activation, as before the conciliator.
    let move_at = sent.iter().position(|line| line == "workspace:1:2");
    let activate_at = sent.iter().position(|line| line == "activate:2");
    assert!(move_at.is_some() && move_at < activate_at, "{sent:?}");

    // The fake window manager never moves the window.
    sent.extend(fx.tick());
    assert_eq!(count(&sent, "workspace:1:2"), 1, "{sent:?}");
    assert_eq!(workspace_of_one(&fx), 2, "the throw is pending");
    clock.advance(RetryPolicy::default().settle_timeout);
    sent.extend(fx.tick());
    assert_eq!(count(&sent, "workspace:1:2"), 2, "{sent:?}");

    clock.advance(RetryPolicy::default().settle_timeout);
    let given_up = Divergence {
        window: WindowId::new(1),
        kind: DivergenceKind::WrongWorkspace {
            expected: CoreWorkspaceId::new(2),
            observed: CoreWorkspaceId::new(0),
        },
        attempts: 2,
        exhausted: true,
    };
    for tick in 0..4 {
        sent.extend(fx.tick());
        assert_eq!(count(&sent, "workspace:1:"), 2, "tick {tick}: {sent:?}");
        assert!(
            fx.session
                .last_reconciliation()
                .divergences
                .contains(&given_up),
            "tick {tick}: {:?}",
            fx.session.last_reconciliation()
        );
        // Given up, the observation decides where the window is again.
        if tick > 0 {
            assert_eq!(workspace_of_one(&fx), 0, "tick {tick}");
        }
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

#[test]
fn a_throw_that_lands_then_a_later_user_move_is_adopted() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    let sent = throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(count(&sent, "workspace:1:2"), 1, "{sent:?}");

    // The window manager moves it, and the user follows it there.
    let mut inventory = snapshot();
    inventory.workspace = tessera_core::WorkspaceId::new(2);
    inventory.windows[0].membership = tessera_core::WorkspaceId::new(2).into();
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.tick();
    assert_eq!(workspace_of_one(&fx), 2);

    // Later the user takes it to workspace 1.
    inventory.windows[0].membership = tessera_core::WorkspaceId::new(1).into();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut after = Vec::new();
    for _ in 0..4 {
        after.extend(fx.tick());
        let reconciliation = fx.session.last_reconciliation();
        assert!(
            reconciliation
                .divergences
                .iter()
                .all(|divergence| divergence.window != WindowId::new(1)),
            "{reconciliation:?}"
        );
        assert_eq!(workspace_of_one(&fx), 1);
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
    assert_eq!(count(&after, "workspace:1:"), 0, "{after:?}");
}

#[test]
fn throwing_again_after_a_given_up_throw_sends_the_move_again() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    // The fake window manager never moves the window: the throw is sent,
    // retried, and given up.
    let mut sent = throw_window_one_to_workspace_two(&mut fx);
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        sent.extend(fx.tick());
    }
    assert_eq!(count(&sent, "workspace:1:2"), 2, "{sent:?}");
    assert_eq!(workspace_of_one(&fx), 0, "given up");

    // The user throws it again: a new request, with a fresh budget.
    let again = throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(count(&again, "workspace:1:2"), 1, "{again:?}");
    assert_eq!(workspace_of_one(&fx), 2);
}

#[test]
fn a_repeated_throw_that_is_given_up_again_is_announced_again_once() {
    let mut fx =
        fixture("layouts: [tall]\ntiling-enabled: false\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    // The fake window manager never moves the window: the throw is sent,
    // retried, and given up. The HUD says so once. Tiling is off, so the
    // throw is the only order of the window.
    throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(not_placed_one(&mut fx), 0, "the throw is still pending");
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
    }
    assert_eq!(workspace_of_one(&fx), 0, "given up");
    assert_eq!(not_placed_one(&mut fx), 1, "the give-up is announced");
    for tick in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
        assert_eq!(not_placed_one(&mut fx), 0, "tick {tick} repeats nothing");
    }

    // The same throw again: the same order value, a new issue. Given up a
    // second time, it is announced again, once.
    throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(not_placed_one(&mut fx), 0, "the new throw is pending");
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
    }
    assert_eq!(workspace_of_one(&fx), 0, "given up again");
    assert_eq!(
        not_placed_one(&mut fx),
        1,
        "the repeated throw's give-up is announced"
    );
    for tick in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
        assert_eq!(not_placed_one(&mut fx), 0, "tick {tick} repeats nothing");
    }
}
