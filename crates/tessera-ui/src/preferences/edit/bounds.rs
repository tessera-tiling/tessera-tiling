// SPDX-License-Identifier: GPL-3.0-or-later
//! Numeric ranges of the number controls and the knob travel of the sliders.

use super::super::{NumericField, key_bounds};
use super::ControlId;

/// Inclusive range a number control accepts, typed or slid: the `CONFIG_KEYS`
/// bounds (the main pane fields are per-layout options outside `CONFIG_KEYS`).
pub fn number_bounds(id: &str) -> Option<(u32, u32)> {
    match ControlId::parse(id)? {
        ControlId::TilingGap => Some(key_bounds("window-margin-size")),
        ControlId::MainPaneRatio => Some(NumericField::MainPaneRatio.bounds()),
        ControlId::MainPaneCount => Some(NumericField::MainPaneCount.bounds()),
        ControlId::MinWidth => Some(key_bounds("window-minimum-width")),
        ControlId::MinHeight => Some(key_bounds("window-minimum-height")),
        ControlId::MaxCount => Some(key_bounds("window-max-count")),
        ControlId::TilingPadding
        | ControlId::PaddingTop
        | ControlId::PaddingRight
        | ControlId::PaddingBottom
        | ControlId::PaddingLeft => Some(NumericField::Padding.bounds()),
        ControlId::HudDuration => Some(key_bounds(tessera_settings::HUD_DURATION_KEY)),
        ControlId::CenteredMaxWidth => {
            Some(key_bounds(tessera_settings::CENTERED_MAX_WIDTH_PERCENT_KEY))
        }
        ControlId::AdaptiveMinColumn => Some(key_bounds(
            tessera_settings::ADAPTIVE_COLUMN_MIN_WIDTH_MM_KEY,
        )),
        // Whole percents: the field steps by one, as the prototype's does.
        ControlId::ResizeInterval => Some((
            tessera_settings::WINDOW_RESIZE_STEP_MIN as u32,
            tessera_settings::WINDOW_RESIZE_STEP_MAX as u32,
        )),
        _ => None,
    }
}

/// Upper end of the knob travel of the wide numbers: the range the knob and the box beside it
/// share, so a typed value past it is refused (`number_bounds` is the configuration's limit).
const SLIDER_TRAVEL_MAX: [(&str, u32); 9] = [
    // The slider for the one distance at the screen edges ends at 64.
    ("tiling.padding", 64),
    // The slider for the margin between windows ends at 64 too.
    ("tiling.gap", 64),
    // The box of a side ends at 200.
    ("spacing.padding-top", 200),
    ("spacing.padding-right", 200),
    ("spacing.padding-bottom", 200),
    ("spacing.padding-left", 200),
    ("layouts.min-width", 100_000),
    ("layouts.min-height", 100_000),
    ("layouts.max-count", 100_000),
];

/// Inclusive range a number row offers, knob and box alike: `number_bounds` capped at its
/// travel. A configured value above it is shown as is and the knob rests at the end.
pub fn slider_bounds(id: &str) -> Option<(u32, u32)> {
    let (low, high) = number_bounds(id)?;
    let travel = SLIDER_TRAVEL_MAX
        .iter()
        .find_map(|(slider, max)| (*slider == id).then_some(*max));
    Some((low, travel.map_or(high, |max| high.min(max))))
}

/// The catalog id of the reason a number row shows for a value out of its range or not a number.
pub fn slider_error_message(id: &str) -> tessera_i18n::Message {
    match ControlId::parse(id) {
        Some(ControlId::TilingGap) => tessera_i18n::ids::ERROR_UI_MARGIN_INVALID,
        Some(ControlId::ResizeInterval) => tessera_i18n::ids::ERROR_UI_WINDOW_RESIZE_INTERVAL,
        _ => tessera_i18n::ids::ERROR_UI_PREFERENCE_NUMBER,
    }
}
