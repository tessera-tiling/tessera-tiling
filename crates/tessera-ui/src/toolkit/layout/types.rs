// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout vocabulary: regions, axes, alignment, size rules, weights and columns.

use super::*;

/// The band of its parent a node belongs to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Region {
    /// Above everything else, full width.
    Header,
    /// At the start of the middle band.
    Sidebar,
    /// The flow of the rest.
    Content,
    /// Below everything else, full width.
    Footer,
    /// Over the whole parent, centred, outside the flow.
    Overlay,
}

/// The direction a container lays its content out.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    pub(super) const fn main(self, size: Size) -> u32 {
        match self {
            Self::Horizontal => size.width,
            Self::Vertical => size.height,
        }
    }

    pub(super) const fn cross(self, size: Size) -> u32 {
        match self {
            Self::Horizontal => size.height,
            Self::Vertical => size.width,
        }
    }

    pub(super) const fn size(self, main: u32, cross: u32) -> Size {
        match self {
            Self::Horizontal => Size {
                width: main,
                height: cross,
            },
            Self::Vertical => Size {
                width: cross,
                height: main,
            },
        }
    }
}

/// Where a container puts its content across its axis.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Align {
    Start,
    Center,
    End,
    /// Every child takes the whole cross extent.
    Stretch,
}

/// How much of the cross extent a node takes.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Span {
    /// Its own, placed by the alignment of its container.
    Content,
    /// All of it, whatever the alignment (a heading above a label and its value).
    Full,
}

/// The extent of a node along the axis of its container (the width of an overlay).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SizeRule {
    /// What it measures, or what its content takes.
    Intrinsic,
    /// What it takes, and never under a measure.
    AtLeast(Measure),
    /// What it takes, and never over a measure.
    AtMost(Measure),
    /// The extent of a control size class.
    Control(ControlSize),
    /// Exactly a measure.
    Metric(Measure),
    /// An equal part of what its siblings leave.
    Fill,
    /// A part of the container: numerator over denominator.
    Fraction(u16, NonZeroU16),
}

impl SizeRule {
    /// The rule along `axis`: a measure (`AtLeast`, `AtMost`, `Metric`) of the other axis says
    /// nothing of this one (the filter field's width in a column), so the extent is
    /// [`SizeRule::Intrinsic`]. The one rule [`placed_layout`], [`solve`] and a library that
    /// reads the `size` of a node apply.
    #[must_use]
    pub fn along(self, axis: Axis) -> Self {
        match self {
            Self::AtLeast(measure) | Self::AtMost(measure) | Self::Metric(measure)
                if measure.axis().is_some_and(|measured| measured != axis) =>
            {
                Self::Intrinsic
            }
            size => size,
        }
    }
}

/// What a node does in the compact form.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Compact {
    Keep,
    /// The axis turns vertical and the children stretch (wrapped row controls). A child that
    /// shares its row out ([`SizeRule::Fill`], [`SizeRule::Fraction`]) is as tall as it is.
    Stack,
    /// The children go onto lines in the compact form only (`flex-wrap: wrap` of a narrow
    /// container): a child that spans the line ([`Span::Full`] in the compact form) takes a
    /// line of its own, the rest keep the first one. The wide form keeps its one line.
    Wrap,
    /// The padding is the compact inset.
    Inset,
    /// The padding stands only at the start, and only in the compact form; the wide form has
    /// none (the line of a row that the compact form moves under its title).
    Indent,
    /// The node and everything under it are gone.
    Hide,
    /// The node exists only in the compact form: it and everything under it are gone otherwise.
    Only,
}

/// The weight of a text, on top of its role in the scale.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Weight {
    Regular,
    /// A little heavier than regular: the title of a row or a window.
    Medium,
    /// Heavier than medium: a mark that stands out of its line, the name of the application.
    Semibold,
    /// Past semibold, short of bold: the heading of a group of a form.
    Heading,
    /// Bold: the heading of a group where the system draws it bold.
    Bold,
}

impl Weight {
    /// The CSS number of the weight, the scale every system's font weights map onto.
    pub const fn css(self) -> u16 {
        match self {
            Self::Regular => 400,
            Self::Medium => 500,
            Self::Semibold => 600,
            Self::Heading => 650,
            Self::Bold => 700,
        }
    }
}

/// How a node gives way when the row it stands in is narrower than its content. The tree
/// carries no number: a library maps the three values to its own mechanism.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum GiveWay {
    /// It keeps its measured size: a grip, a picture, a control, a tag.
    Never,
    /// It shrinks once the parts that give way early have, within its `lines`.
    Late,
    /// It shrinks first, within its `lines`.
    Early,
}

/// The extent a node shares with the nodes at its place in the siblings of its parent (the
/// picture band of every card of one board): each takes the largest of them.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SharedExtent {
    Width,
    Height,
    Both,
}

impl SharedExtent {
    /// `own` grown to `peer` along the shared extent.
    pub fn widen(self, own: Size, peer: Size) -> Size {
        Size {
            width: if self == Self::Height {
                own.width
            } else {
                own.width.max(peer.width)
            },
            height: if self == Self::Width {
                own.height
            } else {
                own.height.max(peer.height)
            },
        }
    }
}

/// The columns of a row of a table, which every row of the table declares the same, so they
/// line up (CSS `grid-template-columns: minmax(least, title fr) repeat(parts, part fr)`): the
/// title column first, empty in a row with no title, then one column for each part, which
/// takes [`SizeRule::Fill`]. [`solve`] and a library that lays the row out natively both read
/// [`Columns::title_width`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Columns {
    /// The least width of the title column, in points.
    pub least: u32,
    /// The share of the title column.
    pub title: u32,
    /// The share of the column of each part.
    pub part: u32,
}

impl Columns {
    /// The width of the title column of a row `room` wide inside its padding, with `parts`
    /// parts and `gap` between two columns: its share of what the gaps leave, never under
    /// `least`. The parts take the rest, one gap after it.
    pub fn title_width(self, room: u32, parts: u32, gap: u32) -> u32 {
        let free = u128::from(room.saturating_sub(parts.saturating_mul(gap)));
        let shares = u128::from(self.title) + u128::from(self.part) * u128::from(parts);
        // Rounded to the nearest point, so no column is a point off its exact share.
        let share = (free * u128::from(self.title) + shares / 2)
            .checked_div(shares)
            .unwrap_or(0);
        u32::try_from(share).unwrap_or(u32::MAX).max(self.least)
    }
}

/// The structure of the header of a fold: a title at the start, a note that ends before the
/// disclosure arrow, and the arrow at the end. Every value is a name; the library translates it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FoldHeader {
    /// Between the edge of the header and the title, and between the arrow and the opposite
    /// edge.
    pub pad_inline: Spacing,
    /// Above and below the title, at the least.
    pub pad_block: Spacing,
    /// The least between the title and the note.
    pub summary_gap: Spacing,
    /// Between the note and the arrow.
    pub arrow_gap: Spacing,
    /// Where the note sits on its line, `Start` and `End` as in the reading direction.
    pub summary_align: Align,
    /// How the title gives way when the header is too narrow for both.
    pub title: GiveWay,
    /// How the note gives way when the header is too narrow for both.
    pub summary: GiveWay,
    /// The weight of the title: it is the name of the fold, a little heavier than the note.
    pub name_weight: Weight,
}

impl FoldHeader {
    /// The header of every fold.
    pub const STANDARD: Self = Self {
        pad_inline: Spacing::RowPadH,
        pad_block: Spacing::ControlPadV,
        summary_gap: Spacing::RowPadH,
        arrow_gap: Spacing::Related,
        summary_align: Align::End,
        title: GiveWay::Late,
        summary: GiveWay::Early,
        name_weight: Weight::Medium,
    };
}
