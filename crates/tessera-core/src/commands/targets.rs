// SPDX-License-Identifier: GPL-3.0-or-later
//! Command targets: the output or window a command acts on, scope exclusion, and the
//! frame effects for the outputs it touched.

use super::Effect;
use crate::error::CoreError;
use crate::layout::WindowId;
use crate::model::{LayoutChoice, OutputId, Session};
use crate::overflow::floors_fit;
use crate::window_limit::windows_to_minimize_for_output;

/// Where a focused-output command is allowed to write.
pub(super) enum Target {
    /// Writes happened; retile exactly these outputs.
    InScope(Vec<OutputId>),
    /// The command resolved to nothing to do (toggle-back with no previous).
    Unchanged,
}

/// `output` when the tiling scope excludes it: the single scope check.
fn out_of_scope(state: &Session, output: OutputId) -> Option<OutputId> {
    (!state.scope_contains(output)).then_some(output)
}

/// The `LeaveUntouched` effects for an output the tiling scope excludes.
pub(super) fn leave_if_excluded(state: &Session, output: OutputId) -> Option<Vec<Effect>> {
    out_of_scope(state, output).map(|output| vec![Effect::LeaveUntouched { output }])
}

/// The focused window's output when the tiling scope excludes it.
///
/// Every command that acts on the focused window calls this first: the brief
/// allows tiling only inside the scope, so an excluded output must not be
/// retiled, reordered, floated, focused, or given a new layout/option value.
pub(super) fn excluded_focus(state: &Session) -> Result<Option<OutputId>, CoreError> {
    let Some(window) = state.active_window else {
        return Ok(None);
    };
    let output = state
        .window(window)
        .ok_or(CoreError::UnknownWindow(window))?
        .output();

    Ok(out_of_scope(state, output))
}

/// The output whose room decides whether a command that rearranges it is refused: `on`, else the
/// one that commands act on. A custom layout in force makes its own frames, so it is never refused.
fn judged_output(state: &Session, on: Option<OutputId>) -> Option<OutputId> {
    let own = on.or_else(|| state.command_output())?;
    let custom = state.policy.custom_layouts
        && matches!(
            state.layout_choice(Some(own)),
            Some(LayoutChoice::Custom(_))
        );
    (state.policy.tiling_enabled && !custom).then_some(own)
}

/// Checks the built-in layout on an output a command or preference would retile.
///
/// # Errors
/// Returns the placement error when the output cannot accommodate the change.
pub fn require_room(state: &Session, output: OutputId) -> Result<(), CoreError> {
    if state.scope_contains(output) && judged_output(state, Some(output)).is_some() {
        state.placements_for_output(output)?;
    }
    Ok(())
}

/// Keep the current frames when an output lacked room both before and after an edit.
///
/// # Errors
/// Returns a new refusal or any other placement error.
pub fn retile_after_change(
    before: &Session,
    after: &Session,
    output: OutputId,
) -> Result<Effect, CoreError> {
    match require_room(after, output) {
        Ok(()) => Ok(Effect::Retile { output }),
        Err(CoreError::Layout(error)) if error.is_refusal() && !floors_fit(before, output) => {
            Ok(Effect::KeepCrowded { output })
        }
        Err(error) => Err(error),
    }
}

/// Outputs to retile after a size change. An already crowded output keeps its
/// frames until a reduction makes enough room, even over several changes.
///
/// # Errors
/// Names the first output to lose room and the placement error.
pub fn size_change_outputs(
    before: &Session,
    after: &Session,
) -> Result<Vec<OutputId>, (OutputId, CoreError)> {
    let mut outputs = Vec::new();
    for output in after.tiled_outputs() {
        if matches!(
            retile_after_change(before, after, output).map_err(|error| (output, error))?,
            Effect::Retile { .. }
        ) {
            outputs.push(output);
        }
    }
    Ok(outputs)
}

/// Runs `change`, which rearranges the windows of an output, and gives its effects. Every
/// command that moves windows or sizes inside an output goes through here: it is refused when
/// `on`, or the output that commands act on, has no room for the result.
///
/// On an output that had no room before it, one step can help and not be enough, so it is not
/// refused. The windows there keep their frames until they fit: a retile would let the overflow
/// policy take one out.
pub(super) fn rearrange(
    state: &mut Session,
    on: Option<OutputId>,
    change: impl FnOnce(&mut Session) -> Result<Target, CoreError>,
) -> Result<Vec<Effect>, CoreError> {
    let crowded = judged_output(state, on).filter(|own| !floors_fit(state, *own));
    let mut target = change(state)?;
    let mut kept = None;
    if let Target::InScope(outputs) = &mut target
        && let Some(own) = crowded
        && !floors_fit(state, own)
    {
        outputs.retain(|output| *output != own);
        kept = Some(Effect::KeepCrowded { output: own });
    }
    let mut effects = target_effects(state, target, on, false)?;
    effects.extend(kept);
    Ok(effects)
}

/// Effects for a [`Target`], optionally announcing the layout HUD.
///
/// A command the user gives to one output, `on` or the one that commands act on, is refused
/// when that output has no room for what it asks: no window leaves an output for a key press.
/// Another output that refuses its windows is left to the overflow policy.
///
/// The layout HUD is only *requested* when the user asked for it: the
/// runtime flag is the projection of `enables-layout-hud`, and the adapter
/// decides how the request is rendered.
pub(super) fn target_effects(
    state: &mut Session,
    target: Target,
    on: Option<OutputId>,
    layout_hud: bool,
) -> Result<Vec<Effect>, CoreError> {
    match target {
        Target::InScope(outputs) => {
            if let Some(own) = on.or_else(|| state.command_output())
                && outputs.contains(&own)
            {
                require_room(state, own)?;
            }
            let mut effects = frame_effects(state, &outputs)?;
            if layout_hud && state.policy.layout_hud && !state.layout_hud_silenced() {
                effects.push(Effect::ShowLayoutHud);
            }
            Ok(effects)
        }
        Target::Unchanged => Ok(Vec::new()),
    }
}

pub(super) fn frame_effects(
    state: &Session,
    outputs: &[OutputId],
) -> Result<Vec<Effect>, CoreError> {
    if !state.policy.tiling_enabled {
        return Ok(Vec::new());
    }
    let mut effects = Vec::new();
    for output in outputs {
        // Upstream minimizes the windows over the limit before the reflow.
        effects.extend(
            windows_to_minimize_for_output(state, *output)
                .into_iter()
                .map(|window| Effect::MinimizeWindow { window }),
        );
        effects.push(match state.placements_for_output(*output) {
            Ok(placements) => Effect::ApplyFrames {
                output: *output,
                placements,
            },
            // The windows of this output do not fit: the session applies the overflow policy
            // to it, and the other outputs keep their frames.
            Err(CoreError::Layout(error)) if error.is_refusal() => {
                Effect::Retile { output: *output }
            }
            Err(error) => return Err(error),
        });
    }
    Ok(effects)
}

pub(super) fn active_window(state: &Session) -> Result<WindowId, CoreError> {
    let window = state.active_window.ok_or(CoreError::NoActiveWindow)?;
    if state.window(window).is_none() {
        return Err(CoreError::UnknownWindow(window));
    }
    Ok(window)
}

/// The index one step from `index` in a ring of `len` entries.
///
/// `len` must not be zero.
pub(super) fn wrap_step(index: usize, len: usize, forward: bool) -> usize {
    if forward {
        (index + 1) % len
    } else {
        (index + len - 1) % len
    }
}

/// The physical monitor survives even when all monitors share one layout slot.
#[derive(Clone, Copy)]
pub(super) struct CommandTarget {
    pub(super) output: Option<OutputId>,
}

impl CommandTarget {
    pub(super) fn resolve(state: &Session, explicit: Option<OutputId>) -> Result<Self, CoreError> {
        if let Some(output) = explicit
            && state.output(output).is_none()
        {
            return Err(CoreError::UnknownOutput(output));
        }
        Ok(Self {
            output: explicit.or_else(|| state.command_output()),
        })
    }

    pub(super) fn excluded(self, state: &Session) -> Option<Vec<Effect>> {
        self.output
            .and_then(|output| leave_if_excluded(state, output))
    }
}
