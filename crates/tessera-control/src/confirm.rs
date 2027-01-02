// SPDX-License-Identifier: GPL-3.0-or-later
//! What a mutation owes the client: the backend operation the pre-check
//! refuses without ([`required_operation`]) and the observation that confirms
//! a pending one ([`Expectation`]).

use tessera_core::commands::Effect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};

use super::SessionFacts;

/// What an effect needs the backend to carry out, in the protocol's own words:
/// the daemon maps each to the operation its backend offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectNeed {
    FocusRequest,
    Sticky,
    WorkspaceMove,
    WorkspaceActivate,
    Minimize,
    WindowMove,
}

/// The backend operation `effect` needs to land, or `None` when the core, the
/// session or an operation every tiling backend has carries it out.
///
/// Exhaustive on purpose (no `_`): a new `Effect` does not compile until it
/// says here what the MCP pre-check owes the client an `unsupported` for.
pub fn required_operation(effect: &Effect) -> Option<EffectNeed> {
    match effect {
        Effect::FocusWindow { .. } | Effect::FocusOutput { .. } => Some(EffectNeed::FocusRequest),
        Effect::AfterMove { effect, .. } => required_operation(effect),
        Effect::SetWindowSticky { .. } => Some(EffectNeed::Sticky),
        Effect::SetWindowWorkspace { .. } => Some(EffectNeed::WorkspaceMove),
        Effect::ActivateWorkspace { .. } | Effect::ActivateWorkspaceAfter { .. } => {
            Some(EffectNeed::WorkspaceActivate)
        }
        Effect::MinimizeWindow { .. } => Some(EffectNeed::Minimize),
        // The frame order of a floating window, which no tiled frame covers.
        Effect::MoveWindowToOutput { .. } => Some(EffectNeed::WindowMove),
        // Placement is a tiling requirement of the backend: its absence is a
        // missing tiling operation, not a per-command refusal.
        Effect::ApplyFrames { .. }
        | Effect::Retile { .. }
        | Effect::LeaveUntouched { .. }
        | Effect::KeepCrowded { .. }
        | Effect::ShowLayoutHud
        | Effect::SetFocusFollowsMouse { .. }
        | Effect::SetTilingEnabled { .. }
        | Effect::SetNewWindowsToMain { .. }
        | Effect::ShowShortcuts
        | Effect::Relaunch
        | Effect::ReevaluateWindows
        | Effect::RestoreWindowPositions
        | Effect::ForwardToCustomLayout { .. }
        | Effect::SaveFocusedWindowRule { .. } => None,
    }
}

/// What a pending mutation waits to see in a backend snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expectation {
    Sticky {
        window: WindowId,
        sticky: bool,
    },
    Workspace {
        window: WindowId,
        workspace: WorkspaceId,
    },
    Focus {
        window: WindowId,
    },
    Output {
        window: WindowId,
        output: OutputId,
    },
    ActiveWorkspace {
        workspace: WorkspaceId,
    },
    Minimized {
        window: WindowId,
    },
}

impl Expectation {
    /// Exhaustive on purpose (no `_`), like [`required_operation`]: an effect
    /// the backend carries out and no arm observes would be confirmed
    /// without anyone looking, so a new `Effect` does not compile until it
    /// says here what can be observed.
    pub fn from_effect(effect: &Effect) -> Option<Self> {
        match *effect {
            Effect::SetWindowSticky { window, sticky } => Some(Self::Sticky { window, sticky }),
            Effect::SetWindowWorkspace {
                window, workspace, ..
            } => Some(Self::Workspace { window, workspace }),
            Effect::FocusWindow { window } => Some(Self::Focus { window }),
            Effect::AfterMove { ref effect, .. } => Self::from_effect(effect),
            Effect::MoveWindowToOutput { window, output, .. } => {
                Some(Self::Output { window, output })
            }
            Effect::ActivateWorkspace { workspace } => Some(Self::ActiveWorkspace { workspace }),
            Effect::MinimizeWindow { window } => Some(Self::Minimized { window }),
            // A snapshot names no focused output: an empty one has no window to be active.
            Effect::FocusOutput { .. } => None,
            // Delayed, and the adapter cancels it when the user moves on: no state to wait for.
            Effect::ActivateWorkspaceAfter { .. } => None,
            // Policy-owned: frames are confirmed by the absence of divergence, the rest is
            // session or HUD state no backend snapshot carries.
            Effect::ApplyFrames { .. }
            | Effect::Retile { .. }
            | Effect::LeaveUntouched { .. }
            | Effect::KeepCrowded { .. }
            | Effect::ShowLayoutHud
            | Effect::SetFocusFollowsMouse { .. }
            | Effect::SetTilingEnabled { .. }
            | Effect::SetNewWindowsToMain { .. }
            | Effect::ShowShortcuts
            | Effect::Relaunch
            | Effect::ReevaluateWindows
            | Effect::RestoreWindowPositions
            | Effect::ForwardToCustomLayout { .. }
            | Effect::SaveFocusedWindowRule { .. } => None,
        }
    }

    pub fn holds(self, facts: &impl SessionFacts) -> bool {
        let state = facts.state();
        match self {
            Self::Sticky { window, sticky } => state
                .window(window)
                .is_some_and(|snapshot| snapshot.is_sticky() == sticky),
            Self::Workspace { window, workspace } => state.window(window).is_some_and(|snapshot| {
                snapshot.intent.workspace.is_none()
                    && snapshot.observed.membership
                        == tessera_core::observed::WindowMembership::One(workspace)
            }),
            Self::Focus { window } => state.active_window() == Some(window),
            // The window is only on the target once no move is pending and a
            // snapshot says so: an intent in flight is not an applied change.
            Self::Output { window, output } => state.window(window).is_some_and(|snapshot| {
                snapshot.intent.output.is_none() && snapshot.observed.output == output
            }),
            // The active space is only ever what a snapshot says.
            Self::ActiveWorkspace { workspace } => state.workspace == workspace,
            Self::Minimized { window } => state.window(window).is_some_and(|snapshot| {
                snapshot.intent.minimized.is_none() && snapshot.observed.minimized.is_known_true()
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tessera_core::actions::MainPaneCommand;

    use super::*;

    const W1: WindowId = WindowId::new(1);

    #[test]
    fn move_owned_focus_waits_for_the_same_observed_window() {
        for movement in [
            tessera_core::observed::WindowMove::Workspace {
                window: W1,
                workspace: WorkspaceId::new(1),
                operation: tessera_core::observed::MoveOperation::new(
                    tessera_core::observed::MoveOrigin::User,
                ),
            },
            tessera_core::observed::WindowMove::Output {
                window: W1,
                output: OutputId::new(1),
                operation: tessera_core::observed::MoveOperation::new(
                    tessera_core::observed::MoveOrigin::User,
                ),
            },
        ] {
            let effect = Effect::AfterMove {
                movement,
                effect: Box::new(Effect::FocusWindow { window: W1 }),
            };
            assert_eq!(
                Expectation::from_effect(&effect),
                Some(Expectation::Focus { window: W1 })
            );
        }
    }

    /// Every `Effect` variant and the need the pre-check holds it to. A new
    /// variant fails to compile in `required_operation`; this table is where
    /// the answer is pinned.
    #[test]
    fn every_effect_maps_to_the_operation_it_needs() {
        use EffectNeed as Need;
        let output = OutputId::new(0);
        let workspace = WorkspaceId::new(1);
        let table = [
            (
                Effect::ApplyFrames {
                    output,
                    placements: Vec::new(),
                },
                None,
            ),
            (Effect::Retile { output }, None),
            (Effect::LeaveUntouched { output }, None),
            (Effect::KeepCrowded { output }, None),
            (Effect::MinimizeWindow { window: W1 }, Some(Need::Minimize)),
            (Effect::ShowLayoutHud, None),
            (Effect::FocusWindow { window: W1 }, Some(Need::FocusRequest)),
            (
                Effect::AfterMove {
                    movement: tessera_core::observed::WindowMove::Output {
                        window: W1,
                        output,
                        operation: tessera_core::observed::MoveOperation::new(
                            tessera_core::observed::MoveOrigin::User,
                        ),
                    },
                    effect: Box::new(Effect::FocusWindow { window: W1 }),
                },
                Some(Need::FocusRequest),
            ),
            (
                Effect::AfterMove {
                    movement: tessera_core::observed::WindowMove::Workspace {
                        window: W1,
                        workspace,
                        operation: tessera_core::observed::MoveOperation::new(
                            tessera_core::observed::MoveOrigin::User,
                        ),
                    },
                    effect: Box::new(Effect::ActivateWorkspace { workspace }),
                },
                Some(Need::WorkspaceActivate),
            ),
            (Effect::FocusOutput { output }, Some(Need::FocusRequest)),
            (
                Effect::MoveWindowToOutput {
                    window: W1,
                    output,
                    operation: tessera_core::observed::MoveOperation::new(
                        tessera_core::observed::MoveOrigin::User,
                    ),
                },
                Some(Need::WindowMove),
            ),
            (
                Effect::SetWindowWorkspace {
                    window: W1,
                    workspace,
                    operation: tessera_core::observed::MoveOperation::new(
                        tessera_core::observed::MoveOrigin::User,
                    ),
                },
                Some(Need::WorkspaceMove),
            ),
            (
                Effect::SetWindowSticky {
                    window: W1,
                    sticky: true,
                },
                Some(Need::Sticky),
            ),
            (
                Effect::ActivateWorkspace { workspace },
                Some(Need::WorkspaceActivate),
            ),
            (
                Effect::ActivateWorkspaceAfter {
                    workspace,
                    waiting_on: workspace,
                    delay: Duration::from_secs(1),
                },
                Some(Need::WorkspaceActivate),
            ),
            (Effect::SetFocusFollowsMouse { enabled: true }, None),
            (Effect::SetTilingEnabled { enabled: true }, None),
            (Effect::SetNewWindowsToMain { enabled: true }, None),
            (Effect::ShowShortcuts, None),
            (Effect::Relaunch, None),
            (Effect::ReevaluateWindows, None),
            (Effect::RestoreWindowPositions, None),
            (
                Effect::ForwardToCustomLayout {
                    command: MainPaneCommand::ExpandMain.into(),
                    output,
                    workspace,
                },
                None,
            ),
        ];
        for (effect, expected) in &table {
            assert_eq!(required_operation(effect), *expected, "{effect:?}");
        }
    }
}
