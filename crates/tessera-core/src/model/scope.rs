// SPDX-License-Identifier: GPL-3.0-or-later
//! The scope of a layout command: which slot it writes and how far the write
//! reaches under the arrangement and layout-memory policy.

use super::{ArrangementMode, LayoutSlot, OutputId, Policy, Session};
use crate::error::CoreError;
use crate::observed::Observed;

/// A command scope resolved under the current policy.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ResolvedScope {
    pub slot: LayoutSlot,
}

/// Which output a layout command acts on when it names none.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TargetOutputPolicy {
    /// The output of the focused window.
    FocusedWindow,
    /// The output under the pointer, else the focused one.
    Pointer,
}

impl Policy {
    /// The target-output policy: the pointer while focus follows the mouse.
    pub const fn target_output_policy(&self) -> TargetOutputPolicy {
        if self.focus_follows_mouse {
            TargetOutputPolicy::Pointer
        } else {
            TargetOutputPolicy::FocusedWindow
        }
    }
}

impl Session {
    /// The output the pointer is on, as last observed.
    pub const fn pointer_output(&self) -> &Observed<OutputId> {
        &self.pointer_output
    }

    /// The scope of a layout command: `hint` when given, else the output the
    /// target-output policy picks. Shared arrangement needs no output.
    pub fn resolve_scope(&self, hint: Option<OutputId>) -> Result<ResolvedScope, CoreError> {
        let output = match self.policy.arrangement {
            ArrangementMode::Shared => None,
            ArrangementMode::IndependentPerOutput => Some(
                hint.or_else(|| self.command_output())
                    .ok_or(CoreError::NoActiveWindow)?,
            ),
        };
        Ok(self.slot_scope(output))
    }

    /// The scope of the slot policy derives for `output`.
    pub(crate) fn slot_scope(&self, output: Option<OutputId>) -> ResolvedScope {
        ResolvedScope {
            slot: self.layout_slot(output),
        }
    }

    /// Creates the slot of every connected output on the active workspace, so a
    /// read for a live scope finds it.
    pub(crate) fn ensure_live_slots(&mut self) {
        let outputs: Vec<OutputId> = self.outputs.iter().map(|o| o.id).collect();
        for output in outputs {
            let scope = self.slot_scope(Some(output));
            self.slot_mut(scope.slot.output);
        }
    }

    /// The output a layout command that names none acts on. While no managed
    /// window has had the focus it is the primary one, or none where one layout is
    /// for all outputs: the command then reaches every output.
    pub fn command_output(&self) -> Option<OutputId> {
        let pointer = match self.policy.target_output_policy() {
            TargetOutputPolicy::Pointer => self
                .pointer_output
                .known()
                .copied()
                .filter(|output| self.output(*output).is_some()),
            TargetOutputPolicy::FocusedWindow => None,
        };
        pointer
            .or_else(|| self.focused_output())
            .or_else(|| match self.policy.arrangement {
                ArrangementMode::Shared => None,
                ArrangementMode::IndependentPerOutput => self.primary_output(),
            })
    }

    pub fn primary_output(&self) -> Option<OutputId> {
        self.outputs.iter().find(|it| it.primary).map(|it| it.id)
    }
}
