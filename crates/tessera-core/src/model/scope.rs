// SPDX-License-Identifier: GPL-3.0-or-later
//! The scope of a layout command: which slot it writes and how far the write
//! reaches under the arrangement and layout-memory policy.

use super::{
    ArrangementMode, LayoutChoice, LayoutMemory, LayoutSlot, OutputId, OutputLayout, Policy,
    Session, SlotLayout,
};
use crate::error::CoreError;
use crate::observed::Observed;

/// How far one write to a layout slot reaches.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ScopeReach {
    /// One output on one workspace.
    ThisSlot,
    /// Every output of the active workspace.
    AllOutputsOfWorkspace,
    /// One output on every workspace.
    AllWorkspacesOfOutput,
    /// Every output on every workspace.
    Everywhere,
}

/// The slot a layout command acts on and how far that reaches.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ResolvedScope {
    pub slot: LayoutSlot,
    pub reach: ScopeReach,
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
        let reach = match (self.policy.arrangement, self.policy.layout_memory) {
            (ArrangementMode::Shared, LayoutMemory::Global) => ScopeReach::Everywhere,
            (ArrangementMode::Shared, LayoutMemory::PerWorkspace) => {
                ScopeReach::AllOutputsOfWorkspace
            }
            (ArrangementMode::IndependentPerOutput, LayoutMemory::Global) => {
                ScopeReach::AllWorkspacesOfOutput
            }
            (ArrangementMode::IndependentPerOutput, LayoutMemory::PerWorkspace) => {
                ScopeReach::ThisSlot
            }
        };
        ResolvedScope {
            slot: self.layout_slot(output),
            reach,
        }
    }

    /// The layout and options in force in `scope`.
    pub fn scope_layout(&self, scope: &ResolvedScope) -> OutputLayout {
        match scope.slot.output {
            None => self.shared_layout(),
            Some(output) => self.output_layout(output).unwrap_or_default(),
        }
    }

    /// The layout and options a layout command that names no output changes: those of the
    /// output it acts on, or the shared ones while it acts on none.
    pub fn command_layout(&self) -> OutputLayout {
        self.resolve_scope(None)
            .map_or_else(|_| self.shared_layout(), |scope| self.scope_layout(&scope))
    }

    /// The slot of `scope`, created from the shared layout when missing.
    pub fn ensure_slot(&mut self, scope: &ResolvedScope) -> &mut SlotLayout {
        let fallback = self.shared_layout();
        self.layouts
            .entry(scope.slot)
            .or_insert_with(|| SlotLayout {
                layout: fallback.layout,
                choice: LayoutChoice::Native,
                options: fallback.options,
            })
    }

    /// Creates the slot of every connected output on the active workspace, so a
    /// read for a live scope finds it.
    pub(crate) fn ensure_live_slots(&mut self) {
        let outputs: Vec<OutputId> = self.outputs.iter().map(|o| o.id).collect();
        for output in outputs {
            let scope = self.slot_scope(Some(output));
            self.ensure_slot(&scope);
        }
    }

    /// The output a layout command that names none acts on.
    pub fn command_output(&self) -> Option<OutputId> {
        let pointer = match self.policy.target_output_policy() {
            TargetOutputPolicy::Pointer => self
                .pointer_output
                .known()
                .copied()
                .filter(|output| self.output(*output).is_some()),
            TargetOutputPolicy::FocusedWindow => None,
        };
        pointer.or_else(|| self.focused_output())
    }
}
