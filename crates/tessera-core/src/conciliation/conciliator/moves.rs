// SPDX-License-Identifier: GPL-3.0-or-later
//! Operation receipts stay on the order, not on whichever intent is current later.

use super::*;
use crate::model::{OutputId, WorkspaceId};
use crate::observed::{MoveOperation, WindowMove};

impl LayoutConciliator {
    fn own_order(&mut self, window: WindowId, order: Order, movement: WindowMove) {
        let same = self.current(window, &order).is_some_and(|ledger| {
            ledger
                .core()
                .movement
                .as_ref()
                .is_some_and(|owner| owner.operation() == movement.operation())
        });
        if !same {
            self.insert(window, order);
            self.orders
                .get_mut(&(window, Slot::of(order)))
                .unwrap()
                .core_mut()
                .movement = Some(movement);
        }
    }

    pub fn order_workspace_move(
        &mut self,
        window: WindowId,
        workspace: WorkspaceId,
        operation: MoveOperation,
    ) {
        self.own_order(
            window,
            Order::Workspace(workspace),
            WindowMove::Workspace {
                window,
                workspace,
                operation,
            },
        );
    }

    /// Owns the frame produced by a pending output move; ordinary tiling uses `plan_frames`.
    pub fn own_output_frame(
        &mut self,
        window: WindowId,
        output: OutputId,
        frame: Rect,
        operation: MoveOperation,
    ) {
        self.own_order(
            window,
            Order::Frame(frame),
            WindowMove::Output {
                window,
                output,
                operation,
            },
        );
    }

    pub fn order_output_move(
        &mut self,
        window: WindowId,
        output: OutputId,
        frame: Rect,
        operation: MoveOperation,
    ) {
        self.own_output_frame(window, output, frame, operation);
        self.frame_ledger(window).unwrap().one_off = true;
    }

    fn move_order(&self, movement: &WindowMove) -> Option<&Ledger> {
        let slot = match movement {
            WindowMove::Workspace { .. } => Slot::Workspace,
            WindowMove::Output { .. } => Slot::Frame,
        };
        self.orders
            .get(&(movement.window(), slot))
            .filter(|ledger| {
                ledger
                    .core()
                    .movement
                    .as_ref()
                    .is_some_and(|owner| owner.operation() == movement.operation())
            })
    }

    pub fn move_order_is_live(&self, movement: &WindowMove) -> bool {
        self.move_order(movement)
            .is_some_and(|ledger| !ledger.is_given_up())
    }

    /// A late refusal cannot withdraw an order that another operation has replaced.
    pub fn withdraw_move(&mut self, movement: &WindowMove) -> bool {
        let Some(order) = self.move_order(movement).map(Ledger::order) else {
            return false;
        };
        self.orders
            .remove(&(movement.window(), Slot::of(order)))
            .is_some()
    }
}
