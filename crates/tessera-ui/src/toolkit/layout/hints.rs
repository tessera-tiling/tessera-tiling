// SPDX-License-Identifier: GPL-3.0-or-later
//! ChildHint: how a child stands among its siblings, every name resolved.

use super::*;

/// How a child stands among its siblings in one form, every name already a number in logical
/// pixels: what [`solve`] and a library place a child by ([`child_hints`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChildHint {
    /// The cross extent the child takes on a line it shares ([`LayoutSpec::span`]).
    pub span: Span,
    /// The form gives the child a line of its own ([`LayoutSpec::span_compact`]).
    pub own_line: bool,
    /// The least width ([`LayoutSpec::min_width`]).
    pub min_width: Option<u32>,
    /// The greatest width of the column inside the padding ([`LayoutSpec::max_width`]).
    pub max_width: Option<u32>,
    /// The least height: a drawn look's, or else the layout's ([`LayoutSpec::min_height`]).
    pub min_height: Option<u32>,
    /// The greatest height in the form ([`LayoutSpec::max_height`],
    /// [`LayoutSpec::compact_max_height`]).
    pub max_height: Option<u32>,
    /// The most lines the text takes ([`LayoutSpec::lines`]).
    pub lines: Option<NonZeroU8>,
    /// Where the text sits on its line in the form ([`LayoutSpec::text_align_in`]).
    pub text_align: Align,
    /// Where an overlay hangs from the node it belongs to ([`LayoutSpec::hang`]).
    pub hang: Option<Hang>,
    /// What the child does in the compact form ([`LayoutSpec::compact`]).
    pub compact: Compact,
    /// The space the line above the child takes ([`divider_space`]); 0 for none.
    pub divider: u32,
    /// The child goes before the title of the row it belongs to ([`LayoutSpec::before_title`]).
    pub before_title: bool,
    /// The child stays with its previous sibling ([`LayoutSpec::keeps_with_previous`]); a kept
    /// run stays together except at a declared break in a run wider than a full line.
    pub keeps_with_previous: bool,
    /// The child may start a line when its kept group exceeds the full line width.
    pub can_break_before: bool,
    /// The child runs on in the last line of the wrapping text before it
    /// ([`LayoutSpec::inline_run`]).
    pub inline_run: bool,
    /// The size of the child's text style, when it declares one ([`LayoutSpec::text`]).
    pub text_size: Option<u32>,
    /// The weight of the child's text ([`LayoutSpec::weight`]).
    pub weight: Weight,
    /// Where the child, an overlay, sits over its window ([`LayoutSpec::anchor`]).
    pub anchor: Option<Anchor>,
    /// The cross extent the child takes in the form ([`LayoutSpec::span_in`]).
    pub form_span: Span,
    /// The share of its line the child takes ([`LayoutSpec::size`]).
    pub size: SizeRule,
    /// The character count the child's text wraps after ([`LayoutSpec::wrap_at`]).
    pub wrap_at: Option<Measure>,
    /// The child floats over its window, out of the flow ([`Region::Overlay`]).
    pub overlay: bool,
    /// The colour role of the child's text ([`LayoutSpec::ink`]).
    pub ink: Option<Color>,
    /// How far the line under the child's title stands in ([`LayoutSpec::note_inset`]).
    pub note_inset: Option<u32>,
    /// What the child is filled with while it is on ([`LayoutSpec::selected_fill`]).
    pub selected_fill: Option<Tint>,
    /// The text style the child declares ([`LayoutSpec::text`]).
    pub text: Option<Text>,
    /// The name of the space before the child, in place of its parent's gap
    /// ([`LayoutSpec::lead`]).
    pub lead: Option<Spacing>,
    /// The child scrolls what it holds past its room ([`LayoutSpec::scrolls`]).
    pub scrolls: bool,
    /// The child stays in view while its siblings scroll ([`LayoutSpec::sticky`]).
    pub sticky: bool,
    /// The child sits in the middle of a wider room ([`LayoutSpec::centered`]).
    pub centered: bool,
    /// The greatest height in the compact form alone ([`LayoutSpec::compact_max_height`]).
    pub compact_max_height: Option<u32>,
    /// The name of the least height, before a table gives it `min_height`
    /// ([`LayoutSpec::min_height`]).
    pub min_height_name: Option<Measure>,
    /// The name of the greatest width, before a table gives it `max_width`
    /// ([`LayoutSpec::max_width`]).
    pub max_width_name: Option<Measure>,
    /// The band of its parent the child belongs to ([`LayoutSpec::region`]).
    pub region: Region,
    /// A line is drawn above the child ([`LayoutSpec::divider`]); `divider` is the space it takes.
    pub ruled: bool,
    /// The space between the line above the child and the child ([`LayoutSpec::divider_pad`]).
    pub divider_pad: Option<Spacing>,
    /// The name of the least width, before a table gives it `min_width`
    /// ([`LayoutSpec::min_width`]).
    pub min_width_name: Option<Measure>,
    /// The name of how far the line under the child's title stands in, before a table gives it
    /// `note_inset` ([`LayoutSpec::note_inset`]).
    pub note_inset_name: Option<Measure>,
    /// The children wrap onto the next line as the node declares it, whatever the form
    /// ([`LayoutSpec::wrap`]).
    pub wraps: bool,
    /// How far the title of the child stands in from the cards under it
    /// ([`LayoutSpec::title_inset`]).
    pub title_inset: Option<Spacing>,
    /// The buttons of the child stand beside its text ([`LayoutSpec::buttons_beside`]).
    pub buttons_beside: bool,
    /// The width of the bar the child draws at its start ([`LayoutSpec::bar`]).
    pub bar: Option<Measure>,
    /// When the child yields its width to its siblings ([`LayoutSpec::give_way`]).
    pub give_way: GiveWay,
    /// The child keeps the width of its widest option ([`LayoutSpec::keeps_widest`]).
    pub keeps_widest: bool,
    /// How the header of the child, a fold, is laid out ([`LayoutSpec::header`]).
    pub header: Option<FoldHeader>,
    /// The child keeps its text on one line ([`LayoutSpec::lines`]).
    pub one_line: bool,
    /// What the child shares with the nodes at its place ([`LayoutSpec::shared_extent`]).
    pub shared_extent: Option<SharedExtent>,
}

impl ChildHint {
    /// The width a field or a note that fills a wrapping line counts with when the line breaks
    /// (`flex: 1 1 <least>`): it stays beside its siblings while they leave it this much, and then
    /// takes what they leave. `None` for a child that counts with its own width.
    pub const fn line_least(&self, kind: NodeKind) -> Option<Measure> {
        match (self.size, kind) {
            (SizeRule::Fill, NodeKind::TextField | NodeKind::Note) => self.min_width_name,
            _ => None,
        }
    }
}
