// SPDX-License-Identifier: GPL-3.0-or-later
//! Output shape classification and the built-in layout suggested for each
//! class.
//!
//! The input is the output's logical frame (not its work area, which panels
//! change) and the physical size the backend reported. An estimated width never
//! takes part: only a reported size can make an output large.

use super::LayoutId;
use crate::PhysicalSize;
use crate::geometry::Rect;

/// An aspect ratio `width / height` as an exact fraction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aspect {
    pub width: u32,
    pub height: u32,
}

/// Outputs narrower than this aspect (exclusive) are portrait.
pub const PORTRAIT_MAX_ASPECT: Aspect = Aspect {
    width: 1,
    height: 1,
};
/// Outputs at least this wide are ultrawide.
pub const ULTRAWIDE_MIN_ASPECT: Aspect = Aspect {
    width: 2,
    height: 1,
};
/// Outputs at least this wide are super-ultrawide.
pub const SUPER_ULTRAWIDE_MIN_ASPECT: Aspect = Aspect {
    width: 3,
    height: 1,
};
/// A reported physical width from which a non-ultrawide output is large.
pub const LARGE_MIN_WIDTH_MM: u32 = 650;

/// The shape class of an output.
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum OutputClass {
    Portrait,
    Standard,
    Ultrawide,
    SuperUltrawide,
    Large,
}

impl OutputClass {
    /// The built-in layout this class suggests; `None` for standard outputs.
    #[must_use]
    pub const fn suggested_layout(self) -> Option<LayoutId> {
        match self {
            Self::Portrait => Some(LayoutId::Row),
            Self::Standard => None,
            Self::Ultrawide | Self::Large => Some(LayoutId::Centered),
            Self::SuperUltrawide => Some(LayoutId::AdaptiveColumns),
        }
    }
}

/// Whether the frame's aspect is at least `bound`, compared exactly.
fn at_least(frame: Rect, bound: Aspect) -> bool {
    u64::from(frame.width()) * u64::from(bound.height)
        >= u64::from(frame.height()) * u64::from(bound.width)
}

/// Classifies an output from its logical frame and reported physical size.
#[must_use]
pub fn classify_output(frame: Rect, physical: PhysicalSize) -> OutputClass {
    if !at_least(frame, PORTRAIT_MAX_ASPECT) {
        OutputClass::Portrait
    } else if at_least(frame, SUPER_ULTRAWIDE_MIN_ASPECT) {
        OutputClass::SuperUltrawide
    } else if at_least(frame, ULTRAWIDE_MIN_ASPECT) {
        OutputClass::Ultrawide
    } else if matches!(physical, PhysicalSize::Reported { width_mm, .. } if width_mm >= LARGE_MIN_WIDTH_MM)
    {
        OutputClass::Large
    } else {
        OutputClass::Standard
    }
}

/// The layout to suggest for an output, or `None` when its class suggests
/// nothing or the suggestion is already the current layout.
#[must_use]
pub fn suggest_layout(frame: Rect, physical: PhysicalSize, current: LayoutId) -> Option<LayoutId> {
    classify_output(frame, physical)
        .suggested_layout()
        .filter(|&layout| layout != current)
}

/// Finds a built-in alternative for a refused exchange without changing the session.
pub fn suggest_builtin_swap_layout(
    state: &crate::Session,
    refusal: &crate::error::ExchangeRefusal,
) -> Option<(LayoutId, SwapScore)> {
    use crate::commands::stage_swap;
    use crate::model::ArrangementMode;

    let [left, right] = refusal.destinations.as_slice() else {
        return None;
    };
    let staged = stage_swap(state, left.window, right.window).ok()?;
    let outputs = match state.policy.arrangement {
        ArrangementMode::Shared => state.tiled_outputs(),
        ArrangementMode::IndependentPerOutput => {
            let mut outputs = vec![refusal.output];
            for destination in &refusal.destinations {
                if !outputs.contains(&destination.output) {
                    outputs.push(destination.output);
                }
            }
            outputs
        }
    };
    let before: Vec<_> = outputs
        .iter()
        .map(|&output| Some((output, state.placements_for_output(output).ok()?)))
        .collect::<Option<_>>()?;
    let mut best: Option<(LayoutId, SwapScore)> = None;
    let mut outside = LayoutId::ALL;
    outside.sort_unstable_by_key(|layout| layout.key());
    let cycle = state.configured_layouts();
    for layout in cycle
        .iter()
        .copied()
        .chain(outside.into_iter().filter(|layout| !cycle.contains(layout)))
    {
        if layout == refusal.layout || layout == LayoutId::Floating {
            continue;
        }
        let mut candidate = staged.clone();
        candidate.set_output_layout(refusal.output, layout);
        if refusal.destinations.iter().any(|destination| {
            candidate.window(destination.window).is_none_or(|window| {
                window.output() != destination.output
                    || destination.rank.is_some_and(|rank| {
                        rank.checked_sub(1).and_then(|index| {
                            candidate
                                .tiled_window_ids(destination.output)
                                .get(index)
                                .copied()
                        }) != Some(destination.window)
                    })
            })
        }) {
            continue;
        }
        let Some(score) = swap_score(&candidate, &before, left.window, right.window) else {
            continue;
        };
        if best.as_ref().is_none_or(|(_, old)| score.better_than(old)) {
            best = Some((layout, score));
        }
    }
    best
}

/// One output's committed and proposed placements for ranking.
pub struct SwapCandidateOutput<'a> {
    pub output: crate::OutputId,
    pub before: &'a [super::Placement],
    pub after: &'a [super::Placement],
    pub main: Option<super::WindowId>,
}

/// Ranks a complete candidate without applying it.
pub fn score_swap_candidate(
    state: &crate::Session,
    outputs: &[SwapCandidateOutput<'_>],
    left: super::WindowId,
    right: super::WindowId,
) -> Option<SwapScore> {
    if outputs.is_empty()
        || outputs.iter().enumerate().any(|(index, plan)| {
            outputs[..index]
                .iter()
                .any(|earlier| earlier.output == plan.output)
        })
    {
        return None;
    }
    for window in [left, right] {
        let output = state.window(window)?.output();
        if !outputs.iter().any(|plan| plan.output == output) {
            return None;
        }
    }
    if state.policy.arrangement == crate::model::ArrangementMode::Shared
        && state
            .tiled_outputs()
            .iter()
            .any(|output| !outputs.iter().any(|plan| plan.output == *output))
    {
        return None;
    }
    let mut score = SwapScore {
        main_fits: true,
        secondary: (1, 1),
        displacement: 0,
    };
    for plan in outputs {
        let output = plan.output;
        let old = plan.before;
        let frames = plan.after;
        let layout = state.effective(Some(output)).layout();
        let area = state.output_work_area(output)?;
        let minimum = state.policy.window_minimum_size;
        if frames.iter().any(|placement| {
            placement.frame.width() < minimum.width || placement.frame.height() < minimum.height
        }) {
            return None;
        }
        let members = state.tiled_window_ids(output);
        if frames.len() != members.len() || state.script_frames_refusal(output, frames).is_some() {
            return None;
        }
        for (index, placement) in frames.iter().enumerate() {
            if frames[..index]
                .iter()
                .any(|other| other.frame.intersection(placement.frame).is_some())
            {
                return None;
            }
        }
        if frames.is_empty() {
            continue;
        }
        let main = match plan.main {
            Some(main) => frames.iter().find(|placement| placement.window == main)?,
            None => frames
                .iter()
                .find(|placement| placement.window == left)
                .or_else(|| frames.iter().find(|placement| placement.window == right))
                .unwrap_or(&frames[0]),
        };
        let tiles: Vec<_> = members
            .iter()
            .map(|&window| super::WindowTile { window })
            .collect();
        let options = state.effective(Some(output)).options;
        let request = state.layout_request(
            output,
            layout,
            area,
            &tiles,
            &options,
            state.tiled_window_count(),
        );
        let empty = &[];
        let floors = super::margins::Floors {
            widths: empty,
            heights: empty,
            ceiling_widths: empty,
            ceiling_heights: empty,
        };
        let margins = super::margins::margin_plan(&request, floors).ok()?;
        if frames.iter().any(|placement| {
            margins.screen_padded_area.intersection(placement.frame) != Some(placement.frame)
        }) {
            return None;
        }
        let interior = margins.area;
        let area_size = u64::from(interior.width()) * u64::from(interior.height());
        let size = |frame: Rect| u64::from(frame.width()) * u64::from(frame.height());
        score.main_fits &=
            u128::from(size(main.frame)) * frames.len() as u128 >= u128::from(area_size);
        for placement in frames {
            if placement.window != main.window {
                let part = size(placement.frame);
                if u128::from(part) * u128::from(score.secondary.1)
                    < u128::from(score.secondary.0) * u128::from(area_size)
                {
                    score.secondary = (part, area_size);
                }
            }
            if placement.window != left && placement.window != right {
                let old_frame = old.iter().find(|old| old.window == placement.window)?.frame;
                let center = |frame: Rect| {
                    (
                        i64::from(frame.x()) * 2 + i64::from(frame.width()),
                        i64::from(frame.y()) * 2 + i64::from(frame.height()),
                    )
                };
                let (x, y) = center(placement.frame);
                let (old_x, old_y) = center(old_frame);
                score.displacement += x.abs_diff(old_x) + y.abs_diff(old_y);
            }
        }
    }
    Some(score)
}

/// A candidate's geometric rank; comparison uses exact fractions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SwapScore {
    main_fits: bool,
    secondary: (u64, u64),
    displacement: u64,
}

impl SwapScore {
    /// Whether this geometry ranks ahead, excluding the order tie-break.
    pub fn better_than(&self, other: &Self) -> bool {
        use std::cmp::Ordering;
        self.main_fits
            .cmp(&other.main_fits)
            .then_with(|| {
                (u128::from(self.secondary.0) * u128::from(other.secondary.1))
                    .cmp(&(u128::from(other.secondary.0) * u128::from(self.secondary.1)))
            })
            .then_with(|| other.displacement.cmp(&self.displacement))
            == Ordering::Greater
    }
}

fn swap_score(
    state: &crate::Session,
    before: &[(crate::OutputId, Vec<super::Placement>)],
    left: super::WindowId,
    right: super::WindowId,
) -> Option<SwapScore> {
    let after = before
        .iter()
        .map(|(output, _)| state.placements_for_output(*output).ok())
        .collect::<Option<Vec<_>>>()?;
    let plans: Vec<_> = before
        .iter()
        .zip(&after)
        .map(|((output, old), frames)| SwapCandidateOutput {
            output: *output,
            before: old,
            after: frames,
            main: state
                .effective(Some(*output))
                .layout()
                .is_paned()
                .then(|| frames.first().map(|p| p.window))
                .flatten(),
        })
        .collect();
    score_swap_candidate(state, &plans, left, right)
}
