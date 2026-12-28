// SPDX-License-Identifier: GPL-3.0-or-later
//! Status roles and selection emphasis supplied to native paint.

use super::component::{Level, Look, NodeState, Symbol};
use super::drawn::DrawnValues;
use super::layout::Rect;
use super::names::Color;

impl DrawnValues {
    pub fn selected_area_border(&self, look: Look, state: &NodeState) -> Option<u32> {
        (look == Look::AreaCard && matches!(state, NodeState::Checked(true)))
            .then_some(self.areas.selected_border_width)
    }
}

pub const fn banner_title_ink(look: Look) -> Option<Color> {
    if matches!(look, Look::BannerTitle) {
        Some(Color::Text)
    } else {
        None
    }
}

pub const fn level_ink(level: Level) -> Color {
    match level {
        Level::Info => Color::Accent,
        Level::Failure => Color::Danger,
        Level::Warning => Color::Warning,
        Level::Success => Color::Success,
    }
}

pub const fn notice_icon(symbol: Option<Symbol>) -> (&'static str, Color) {
    match symbol {
        Some(Symbol::Level(level)) => {
            let glyph = match level {
                Level::Info => "ℹ",
                Level::Failure => "!",
                Level::Warning => "⚠",
                Level::Success => "✓",
            };
            (glyph, level_ink(level))
        }
        Some(Symbol::StatusDenied) => ("⊘", Color::DisabledText),
        _ => ("ℹ", Color::Text),
    }
}

pub const fn status_glyph(level: Level, requested: Symbol) -> (Symbol, Color) {
    let level = match requested {
        Symbol::Level(level) => level,
        _ => level,
    };
    let glyph = match requested {
        Symbol::StatusGranted | Symbol::StatusDenied | Symbol::Warning | Symbol::Level(_) => {
            requested
        }
        _ => Symbol::Level(level),
    };
    (glyph, level_ink(level))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BandInk {
    Accent,
    Danger,
    Warning,
    Success,
    Positive,
    Muted,
}

impl BandInk {
    pub const fn key(self) -> &'static str {
        match self {
            Self::Accent => "accent",
            Self::Danger => "danger",
            Self::Warning => "warning",
            Self::Success => "success",
            Self::Positive => "positive",
            Self::Muted => "muted",
        }
    }
}

pub const fn status_band_ink(level: Option<Level>, on: bool) -> BandInk {
    match level {
        Some(Level::Info) => BandInk::Accent,
        Some(Level::Failure) => BandInk::Danger,
        Some(Level::Warning) => BandInk::Warning,
        Some(Level::Success) => BandInk::Success,
        None if on => BandInk::Positive,
        None => BandInk::Muted,
    }
}

pub fn described_row_title(
    frame: Rect,
    description: Rect,
    gap: u32,
    line: impl FnOnce(u32) -> u32,
) -> (u32, u32, u32) {
    let above = line(description.width) + gap;
    (
        description.x.saturating_sub(frame.x),
        description.y.saturating_sub(frame.y + above),
        description.width,
    )
}

pub fn trailing_row_title(
    frame: Rect,
    first_control_offset: Option<u32>,
    inset: u32,
    gap: u32,
    line: impl FnOnce(u32) -> u32,
) -> (u32, u32, u32) {
    let room = first_control_offset
        .unwrap_or(frame.width)
        .saturating_sub((2 * inset).max(gap));
    (inset, frame.height.saturating_sub(line(room)) / 2, room)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn information_icon_uses_the_theme_accent() {
        assert_eq!(
            notice_icon(Some(Symbol::Level(Level::Info))).1,
            Color::Accent
        );
    }

    #[test]
    fn a_checked_fold_does_not_get_the_selected_area_outline() {
        let drawn = DrawnValues::DEFAULT;
        assert_eq!(
            drawn.selected_area_border(Look::AreaCard, &NodeState::Checked(true)),
            Some(drawn.areas.selected_border_width)
        );
        assert_eq!(
            drawn.selected_area_border(Look::AreaCard, &NodeState::Checked(false)),
            None
        );
        assert_eq!(
            drawn.selected_area_border(Look::Plain, &NodeState::Checked(true)),
            None
        );
        assert_eq!(banner_title_ink(Look::BannerTitle), Some(Color::Text));
        assert_eq!(banner_title_ink(Look::Help), None);
    }

    #[test]
    fn row_title_uses_description_or_measured_control_room() {
        let frame = Rect {
            x: 100,
            y: 20,
            width: 150,
            height: 40,
        };
        let description = Rect {
            x: 114,
            y: 48,
            width: 80,
            height: 10,
        };
        assert_eq!(
            described_row_title(frame, description, 2, |room| {
                assert_eq!(room, 80);
                12
            }),
            (14, 14, 80)
        );
        assert_eq!(
            trailing_row_title(frame, Some(90), 14, 12, |room| {
                assert_eq!(room, 62);
                12
            }),
            (14, 14, 62)
        );
        assert_eq!(
            trailing_row_title(frame, Some(90), 4, 22, |room| {
                assert_eq!(room, 68);
                12
            }),
            (4, 14, 68)
        );
    }

    #[test]
    fn status_ink_keeps_explicit_levels_and_native_fallbacks() {
        assert_eq!(status_band_ink(Some(Level::Failure), true), BandInk::Danger);
        assert_eq!(status_band_ink(Some(Level::Info), false), BandInk::Accent);
        assert_eq!(status_band_ink(None, true), BandInk::Positive);
        assert_eq!(status_band_ink(None, false), BandInk::Muted);
        assert_eq!(
            status_glyph(Level::Warning, Symbol::StatusGranted),
            (Symbol::StatusGranted, Color::Warning)
        );
    }
}
