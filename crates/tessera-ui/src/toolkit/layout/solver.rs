// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout solver: the space it lays out and the state it carries.

use super::*;

mod allocation;
pub use allocation::{
    FlowMeasure, InlineMeasure, allocate_inline_line, allocate_measured_flow, segment_widths,
};
#[cfg(test)]
mod allocation_contract;
mod chords;
pub use chords::{flow_frames_with_chord, kept_group_width};
mod content;
mod lines;
mod native_flow;
pub use native_flow::{
    CompactWrap, TrackShare, WrapTrack, allocate_row, can_inline_sentence, desktop_text_scale,
    layout_pass_allowed, peer_cross_alignment, text_scale_percent, text_scaled_length,
};
mod place;
mod sizes;
use sizes::share_segments;
mod spacing;
mod titles;

/// The room a flow has. No height means the flow is being measured, not placed.
#[derive(Clone, Copy)]
pub(super) struct Space {
    pub(super) width: u32,
    pub(super) height: Option<u32>,
}

/// How a flow lays its children out.
#[derive(Clone, Copy)]
pub(super) struct Flow {
    pub(super) axis: Axis,
    pub(super) gap: u32,
    pub(super) align: Align,
    /// Children that do not fit on a line go on the next, `line_gap` below.
    pub(super) wrap: bool,
    pub(super) line_gap: u32,
    /// A part ([`SizeRule::Fill`], [`SizeRule::Fraction`]) shares the main extent
    /// ([`shares_extent`]); otherwise it is read as `Intrinsic`.
    pub(super) shares: bool,
    pub(super) grid: Option<(Measure, u32)>,
    /// A row whose own title leads: its children trail, so the title keeps the lead.
    pub(super) trail: bool,
    pub(super) glyph: u32,
    /// A child that spans the line ([`Span::Full`] in the compact form) takes one of its own:
    /// the flow of a [`Compact::Wrap`] node in the compact form.
    pub(super) full_lines: bool,
    /// The buttons among the children end the line ([`LayoutSpec::buttons`] at [`Align::End`]):
    /// the run they make stands against its end, whatever the children before it leave free.
    pub(super) buttons_end: bool,
    /// The children are equal parts of their line ([`segments_share_line`]).
    pub(super) equal: bool,
}

impl Flow {
    /// A band of the container (header, footer, sidebar): its children stretch across.
    pub(super) const fn band(axis: Axis, gap: u32) -> Self {
        Self {
            axis,
            gap,
            align: Align::Stretch,
            wrap: false,
            line_gap: gap,
            shares: true,
            grid: None,
            trail: false,
            glyph: 0,
            full_lines: false,
            buttons_end: false,
            equal: false,
        }
    }
}

/// The visible children of a node, by region.
#[derive(Default)]
pub(super) struct Sections<'a> {
    pub(super) header: Vec<&'a TreeNode>,
    pub(super) sidebar: Vec<&'a TreeNode>,
    pub(super) content: Vec<&'a TreeNode>,
    pub(super) footer: Vec<&'a TreeNode>,
    pub(super) overlay: Vec<&'a TreeNode>,
}

/// The sizes of the bands around the content of a node.
pub(super) struct Chrome {
    pub(super) header: Size,
    pub(super) sidebar: Size,
    pub(super) footer: Size,
    pub(super) header_gap: u32,
}

pub(super) struct Solver<'a, T, M> {
    pub(super) table: &'a T,
    pub(super) drawn: &'a DrawnValues,
    pub(super) measure: &'a M,
    /// The last line a wrapping text node takes at a width, as the library breaks it: what a
    /// child that runs on in it ([`LayoutSpec::inline_run`]) stands after. None where unknown.
    pub(super) last_line: &'a dyn Fn(&TreeNode, u32) -> Option<Size>,
    pub(super) compact: bool,
    /// The one row turned vertical at its width ([`stack_width`]); only compared, never read.
    pub(super) turned: Option<*const TreeNode>,
    /// How far in each note stands from the start of its column ([`note_insets`]).
    pub(super) insets: &'a std::collections::HashMap<NodeId, u32>,
    /// The nodes each node that declares a [`SharedExtent`] shares it with ([`shared_peers`]).
    pub(super) shared: &'a std::collections::HashMap<NodeId, Vec<&'a TreeNode>>,
}

impl<T: TranslationTable, M> Solver<'_, T, M> {
    /// The container `node` holds its children in, in the solver's form.
    pub(super) const fn container(&self, node: &TreeNode) -> ContainerHint {
        container_hints(node, self.compact, self.drawn)
    }

    /// How `node` stands among its siblings in the solver's form.
    pub(super) fn child(&self, node: &TreeNode) -> ChildHint {
        child_hints(node, self.compact, self.table, self.drawn)
    }
}
