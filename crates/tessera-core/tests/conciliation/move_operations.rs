// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;
use std::time::Instant;
use tessera_core::conciliation::{LayoutConciliator, ObservedWindow, RetryPolicy};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::observed::{MoveOperation, MoveOrigin};
use tessera_core::{OutputId, WorkspaceId};

fn withdraw_after_replacement(same_operation: bool) {
    let window = WindowId::new(1);
    let output = OutputId::new(1);
    let now = Instant::now();
    let observed = [ObservedWindow {
        window,
        frame: Rect::new(0, 0, 400, 600).unwrap(),
        workspace: WorkspaceId::new(0),
        mapped: true,
        fullscreen: false,
    }];
    let first_frame = Rect::new(1000, 0, 400, 600).unwrap();
    let first = MoveOperation::new(MoveOrigin::User);
    let mut conciliator = LayoutConciliator::new(RetryPolicy::default());
    conciliator.order_output_move(window, output, first_frame, first.clone());
    let sent = conciliator.reconcile(&observed, &HashSet::new(), now);
    let refused = sent.corrections[0].movement().unwrap().clone();

    let latest = if same_operation {
        conciliator.own_output_frame(
            window,
            output,
            Rect::new(1000, 0, 350, 600).unwrap(),
            first.clone(),
        );
        first
    } else {
        let next = MoveOperation::new(MoveOrigin::User);
        conciliator.order_output_move(window, output, first_frame, next.clone());
        next
    };
    assert_eq!(conciliator.withdraw_move(&refused), same_operation);
    let result = conciliator.reconcile(&observed, &HashSet::new(), now);
    if same_operation {
        assert!(conciliator.orders_view(now).is_empty());
        assert!(result.corrections.is_empty());
    } else {
        assert_eq!(result.corrections.len(), 1);
        assert_eq!(
            result.corrections[0].movement().unwrap().operation(),
            &latest
        );
    }
}

#[test]
fn refusal_withdraws_the_same_operation_after_its_frame_is_refined() {
    withdraw_after_replacement(true);
}

#[test]
fn refusal_keeps_a_newer_operation_with_the_same_frame() {
    withdraw_after_replacement(false);
}
