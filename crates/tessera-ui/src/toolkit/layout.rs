// SPDX-License-Identifier: GPL-3.0-or-later
//! The structure of a surface and the pure resolver that turns it into frames.
//!
//! A node declares order (its place among its siblings), region, axis, alignment, spacing
//! and size rule, all as names: no number of design lives here. A library gives each name
//! its native value with one [`TranslationTable`] and the single fact it measures itself,
//! the intrinsic size of a control (E3). GTK, Qt and AppKit hand the structure to their
//! native container ([`container_hints`], [`child_hints`]); WinUI 3 builds its own panels
//! from the same hints; iced places each node at its [`Frame`] from [`solve`].
//!
//! Widths are cut at the edge of the parent. A page taller than its window scrolls in its peer,
//! so heights are never cut, except a dialog's: an overlay is never taller than the area it
//! sits over ([`dialog_size_within`] gives the same rule to a library that opens a window).

use std::num::{NonZeroU8, NonZeroU16};
use std::ops::Range;

use tessera_core::geometry::{Point, Rect as ScreenRect};

use super::component::{Look, NodeKind, NodeState, Symbol, Tree, TreeNode};
use super::design_values::DesignValues;
use super::drawn::{CardValues, DrawnValues};
use super::id::{NodeId, Surface};
use super::names::{Color, ControlSize, Measure, Spacing, Text, Tint};

mod anchor;
mod flow;
mod frame;
mod grid;
mod hints;
mod measure;
mod row_fitting;
mod solver;
mod spec;
mod types;
pub use anchor::*;
pub use flow::*;
pub use frame::*;
pub use grid::*;
pub use hints::*;
pub use measure::*;
pub use row_fitting::*;
use solver::*;
pub use solver::{
    CompactWrap, FlowMeasure, InlineMeasure, TrackShare, WrapTrack, allocate_inline_line,
    allocate_measured_flow, allocate_row, can_inline_sentence, desktop_text_scale,
    flow_frames_with_chord, kept_group_width, layout_pass_allowed, peer_cross_alignment,
    segment_widths, text_scale_percent, text_scaled_length,
};
pub use spec::*;
pub use types::*;
/// Minimum characters reserved for chosen values that must wrap without collapsing.
pub const VALUE_TEXT_MIN_CHARS: i32 = 12;
/// Maximum minimum height of the preferences sidebar, in logical pixels.
pub const SIDEBAR_MAX_MINIMUM_HEIGHT: i32 = 200;

/// Gap between a window row's columns, using the larger of the native measures.
pub fn window_row_gap(row_padding: f64, related: f64) -> f64 {
    row_padding.max(related)
}

/// Width shared by the assignment table and the two-cell cycle above it.
pub fn assignment_table_width(cell: f64, padding: f64) -> f64 {
    cell * 2.0 + padding
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slot {
    Content,
    BeforeTitle,
    Header,
    Middle,
    Overlay,
    Below,
    UnderTitle,
    Footer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SlotContainer {
    Ordinary,
    Alert,
    Row,
    Shell,
}

pub const fn child_slot(
    container: SlotContainer,
    region: Region,
    kind: NodeKind,
    before_title: bool,
) -> Slot {
    match (container, region) {
        (SlotContainer::Alert, _) if matches!(kind, NodeKind::Button) => Slot::Footer,
        (SlotContainer::Row, _) if matches!(kind, NodeKind::Feedback) => Slot::Below,
        (SlotContainer::Row, _) if matches!(kind, NodeKind::Note) => Slot::UnderTitle,
        (SlotContainer::Row, _) if before_title => Slot::BeforeTitle,
        (SlotContainer::Shell, Region::Header) => Slot::Header,
        (SlotContainer::Shell, Region::Sidebar | Region::Content) => Slot::Middle,
        (_, Region::Overlay) => Slot::Overlay,
        _ => Slot::Content,
    }
}

#[cfg(test)]
mod tests;
