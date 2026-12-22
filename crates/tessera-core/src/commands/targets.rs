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
///
/// `OutOfScope` carries the offending output so the adapter receives an
/// explicit "leave it alone" effect instead of silence, and it guarantees no
/// state was written.
pub(super) enum Target {
    /// Writes happened; retile exactly these outputs.
    InScope(Vec<OutputId>),
    /// The focused output is outside the tiling scope; nothing was written.
    OutOfScope(OutputId),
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

/// The output whose room decides whether a size or layout command is refused: `on`, else the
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

/// The output of a size command when its windows have no room even before the command.
pub(super) fn crowded_output(state: &Session, on: Option<OutputId>) -> Option<OutputId> {
    judged_output(state, on).filter(|own| !floors_fit(state, *own))
}

/// Effects of a size command, where `crowded` is what [`crowded_output`] gave before it.
///
/// On a crowded output one step can help and not be enough, so it is not refused. The windows
/// there keep their frames until they fit: a retile would let the overflow policy take one out.
pub(super) fn size_effects(
    state: &mut Session,
    mut target: Target,
    on: Option<OutputId>,
    crowded: Option<OutputId>,
) -> Result<Vec<Effect>, CoreError> {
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

/// The output a layout command acts on when the tiling scope excludes it: the one the command
/// names, else the focused window's.
pub(super) fn excluded_target(
    state: &Session,
    named: Option<OutputId>,
) -> Result<Option<OutputId>, CoreError> {
    match named {
        Some(output) => Ok(out_of_scope(state, output)),
        None => excluded_focus(state),
    }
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
            if let Some(own) = judged_output(state, on)
                && outputs.contains(&own)
            {
                state.placements_for_output(own)?;
            }
            let mut effects = frame_effects(state, &outputs)?;
            if layout_hud && state.policy.layout_hud && !state.layout_hud_silenced() {
                effects.push(Effect::ShowLayoutHud);
            }
            Ok(effects)
        }
        Target::OutOfScope(output) => Ok(vec![Effect::LeaveUntouched { output }]),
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
