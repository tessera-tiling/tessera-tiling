// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout decisions applied to measured native controls.

use super::*;

pub const fn can_inline_sentence(room: i32, width: i32, right_to_left: bool) -> bool {
    room >= width && !right_to_left
}

pub fn peer_cross_alignment(
    align: Align,
    axis: Axis,
    kind: NodeKind,
    span: Span,
    native_content_width: impl FnOnce() -> bool,
) -> Align {
    match (span, align) {
        (Span::Full, _) => Align::Stretch,
        (Span::Content, Align::Stretch)
            if !stretches_across(align, axis, kind, span)
                || (axis == Axis::Vertical && native_content_width()) =>
        {
            Align::Start
        }
        _ => align,
    }
}

pub struct RowAllocation {
    pub expand_title: bool,
    pub controls: Align,
}

pub fn allocate_row(
    stacked: bool,
    titled: bool,
    align: Align,
    has_fill: impl FnOnce() -> bool,
) -> RowAllocation {
    let fills = !stacked && has_fill();
    RowAllocation {
        expand_title: titled && !fills,
        controls: if align == Align::Stretch || fills {
            Align::Stretch
        } else if stacked || !titled {
            Align::Start
        } else {
            Align::End
        },
    }
}

pub fn desktop_text_scale(dpi: Option<f64>) -> f64 {
    (dpi.unwrap_or(96.0) / 96.0).max(1.0)
}

pub fn text_scaled_length(width: u32, scale: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let scaled = (f64::from(width) * scale.max(1.0)).ceil() as u32;
    scaled
}

pub fn text_scale_percent(scale: f64) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = (scale.max(1.0) * 100.0).round() as u32;
    percent
}

pub const fn layout_pass_allowed(entries: u32, distinct_seen: u32) -> bool {
    distinct_seen <= entries
}

pub struct CompactWrap {
    compact: bool,
    room: u32,
    gap: u32,
}

impl CompactWrap {
    pub fn new(
        compact: bool,
        rule: Compact,
        actual_room: u32,
        compact_page_pad: u32,
        gap: Option<Spacing>,
        pad: Option<Spacing>,
        table: &impl TranslationTable,
    ) -> Self {
        let compact = compact && rule == Compact::Wrap;
        let available = if compact {
            WindowSpec::PREFERENCES
                .narrow_width()
                .saturating_sub(2 * compact_page_pad)
                .min(actual_room)
        } else {
            actual_room
        };
        Self {
            compact,
            room: available.saturating_sub(2 * table.spacing(pad.unwrap_or(Spacing::Tight))),
            gap: table.spacing(gap.unwrap_or(Spacing::Tight)),
        }
    }

    pub const fn room(&self) -> u32 {
        self.room
    }
    pub const fn gap(&self) -> u32 {
        self.gap
    }

    /// The width a part counts with when the line breaks; `least` is its
    /// [`ChildHint::line_least`] in the table of the library.
    pub fn part_width(
        &self,
        size: SizeRule,
        own_line: bool,
        least: Option<u32>,
        measured: impl FnOnce() -> u32,
    ) -> u32 {
        if self.compact && own_line && size != SizeRule::Fill {
            self.room
        } else {
            least.unwrap_or_else(measured)
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum WrapTrack {
    Intrinsic,
    Fields,
    Fill,
}

#[derive(Debug, Eq, PartialEq)]
pub enum TrackShare {
    Intrinsic,
    Equal,
}

impl WrapTrack {
    pub fn for_line(parts: impl Iterator<Item = (NodeKind, SizeRule)>) -> Self {
        let mut track = Self::Intrinsic;
        for (kind, size) in parts {
            if kind == NodeKind::TextField {
                return Self::Fields;
            }
            if size == SizeRule::Fill {
                track = Self::Fill;
            }
        }
        track
    }

    pub fn track(self, kind: NodeKind, size: SizeRule, keeps_widest: bool) -> TrackShare {
        let equal = match self {
            Self::Intrinsic => false,
            Self::Fill => size == SizeRule::Fill,
            Self::Fields => {
                kind == NodeKind::TextField || (kind == NodeKind::Choice && keeps_widest)
            }
        };
        if equal {
            TrackShare::Equal
        } else {
            TrackShare::Intrinsic
        }
    }
}
