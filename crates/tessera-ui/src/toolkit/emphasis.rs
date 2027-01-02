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

pub const fn banner_mark(symbol: Option<Symbol>) -> Option<Symbol> {
    match symbol {
        Some(Symbol::Level(Level::Failure)) => Some(Symbol::Level(Level::Warning)),
        _ => symbol,
    }
}

pub const fn answer_fill(level: Level, fill: Option<Color>) -> Option<Color> {
    if matches!(level, Level::Failure) && fill.is_some() {
        Some(Color::Danger)
    } else {
        fill
    }
}

pub fn banner_icon_frame(frame: Rect, inset: u32, side: u32) -> Rect {
    Rect {
        x: frame.x + inset,
        y: frame.y + frame.height.saturating_sub(side) / 2,
        width: side,
        height: side,
    }
}

pub fn banner_ink(scheme: &super::drawn::SchemeValues, level: Level) -> super::names::ColorSpec {
    match level {
        Level::Failure => scheme.danger,
        Level::Warning => super::names::ColorSpec::role(Color::Warning),
        Level::Success => super::names::ColorSpec::role(Color::Success),
        Level::Info => scheme.accent_soft_ink,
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

/// `node` as the glyph that leads it draws: a symbol that names no state becomes the glyph of
/// the node's level, in the ink of that level.
pub fn leading_glyph(node: &super::factory::ResolvedNode) -> super::factory::ResolvedNode {
    let mut glyph = node.clone();
    if let Some(requested) = node.symbol {
        let (symbol, ink) = status_glyph(node.level, requested);
        glyph.symbol = Some(symbol);
        glyph.layout.ink = Some(ink);
    }
    glyph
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

/// Where a row without a description draws its title in `frame`: its start, its top and its
/// room. `parts` is the start and the top of the parts it holds, `inset` its inline and block
/// padding, and `line` the height of the title in a room. Parts under the title leave it the
/// whole line; parts beside it leave what is before them.
pub fn trailing_row_title(
    frame: Rect,
    parts: Option<(u32, u32)>,
    (inset, block): (u32, u32),
    gap: u32,
    line: impl Fn(u32) -> u32,
) -> (u32, u32, u32) {
    let whole = frame.width.saturating_sub(2 * inset);
    if parts.is_some_and(|(start, top)| start <= inset && top >= block + line(whole)) {
        return (inset, block, whole);
    }
    let room = parts
        .map_or(frame.width, |(start, _)| start)
        .saturating_sub((2 * inset).max(gap));
    (inset, frame.height.saturating_sub(line(room)) / 2, room)
}

#[cfg(test)]
mod banner_tests {
    use super::*;

    #[test]
    fn banner_level_selects_its_semantic_ink() {
        use crate::toolkit::names::ColorSpec;
        let scheme = &DrawnValues::DEFAULT.light;
        assert_eq!(banner_ink(scheme, Level::Failure), scheme.danger);
        assert_eq!(
            banner_ink(scheme, Level::Warning),
            ColorSpec::role(Color::Warning)
        );
        assert_eq!(
            banner_ink(scheme, Level::Success),
            ColorSpec::role(Color::Success)
        );
        assert_eq!(banner_ink(scheme, Level::Info), scheme.accent_soft_ink);
    }

    #[test]
    fn banner_icon_is_inset_and_centred_in_the_band() {
        let frame = Rect {
            x: 10,
            y: 20,
            width: 200,
            height: 40,
        };
        assert_eq!(
            banner_icon_frame(frame, 8, 16),
            Rect {
                x: 18,
                y: 32,
                width: 16,
                height: 16
            }
        );
        assert_eq!(banner_icon_frame(frame, 0, 60).y, 20);
    }

    #[test]
    fn failure_question_marks_only_filled_answers_destructive() {
        assert_eq!(
            answer_fill(Level::Failure, Some(Color::Accent)),
            Some(Color::Danger)
        );
        assert_eq!(answer_fill(Level::Failure, None), None);
        assert_eq!(
            answer_fill(Level::Info, Some(Color::Accent)),
            Some(Color::Accent)
        );
    }

    #[test]
    fn failure_banner_uses_the_warning_mark_without_changing_other_symbols() {
        assert_eq!(
            banner_mark(Some(Symbol::Level(Level::Failure))),
            Some(Symbol::Level(Level::Warning))
        );
        assert_eq!(
            banner_mark(Some(Symbol::StatusDenied)),
            Some(Symbol::StatusDenied)
        );
    }

    #[test]
    fn information_icon_uses_the_theme_accent() {
        assert_eq!(
            notice_icon(Some(Symbol::Level(Level::Info))).1,
            Color::Accent
        );
    }
}

#[cfg(test)]
mod row_tests {
    use super::*;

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
            trailing_row_title(frame, Some((90, 5)), (14, 9), 12, |room| {
                assert_eq!(room, 62);
                12
            }),
            (14, 14, 62)
        );
        assert_eq!(
            trailing_row_title(frame, Some((90, 5)), (4, 9), 22, |room| {
                assert_eq!(room, 68);
                12
            }),
            (4, 14, 68)
        );
    }

    /// Red when parts under the title, which start where it starts, leave it no room.
    #[test]
    fn a_row_title_over_its_parts_has_the_whole_line() {
        let frame = Rect {
            x: 10,
            y: 20,
            width: 200,
            height: 80,
        };
        let title = |parts| trailing_row_title(frame, Some(parts), (14, 9), 12, |_| 20);
        assert_eq!(title((14, 37)), (14, 9, 172));
        assert_eq!(title((90, 37)), (14, 30, 62), "the parts stand beside it");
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
