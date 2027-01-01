// SPDX-License-Identifier: GPL-3.0-or-later
//! Fit the pieces of a row once the native renderer measures them.
use super::*;
use crate::toolkit::component::TagTone;

pub const fn fitted_row_axis(compact: bool) -> Axis {
    if compact {
        Axis::Vertical
    } else {
        Axis::Horizontal
    }
}

pub const NUMBER_STEPPERS_VISIBLE: bool = false;

/// The width of the box of a number: `least`, the width its system declares, grown by the text
/// scale of the reader, so a larger font cuts no digit.
pub fn number_box_width(least: u32, text_scale: f64) -> u32 {
    text_scaled_length(least, text_scale)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaddedButtonSize {
    pub inline_inset: f64,
    pub width: f64,
}

/// Resolved text-button inset and width, retaining its intrinsic width; icon-only buttons stay native.
pub fn padded_button_size(
    intrinsic: f64,
    content: f64,
    padding: u32,
    border: u32,
    captioned: bool,
) -> Option<PaddedButtonSize> {
    if !captioned {
        return None;
    }
    let inline_inset = f64::from(padding) + f64::from(border);
    Some(PaddedButtonSize {
        inline_inset,
        width: intrinsic.max(content + 2.0 * inline_inset),
    })
}

#[cfg(test)]
#[path = "button_size_tests.rs"]
mod button_size_tests;

pub struct ComboRowForm {
    pub axis: Axis,
    pub expand_value: bool,
    pub value_anchor: f32,
}

pub const fn combo_row_form(compact: bool) -> ComboRowForm {
    ComboRowForm {
        axis: fitted_row_axis(compact),
        expand_value: compact,
        value_anchor: if compact { 0.0 } else { 1.0 },
    }
}

pub const fn combo_label_lookup_continues(callbacks: u8) -> bool {
    callbacks < 121
}

pub const fn fold_summary_line_limit(stacked: bool) -> Option<std::num::NonZeroU8> {
    if stacked {
        None
    } else {
        Some(std::num::NonZeroU8::MIN)
    }
}

pub fn collapsible_title_width(intrinsic: f64, room: f64) -> f64 {
    intrinsic.min(room / 2.0)
}

pub const fn form_grid_columns(
    flowing: bool,
    card: bool,
    side_help: bool,
    wide: bool,
    compact_inline: bool,
) -> u32 {
    if flowing {
        4
    } else if card || side_help {
        3
    } else if wide || compact_inline {
        2
    } else {
        1
    }
}

pub const fn row_height_measure(described: bool) -> Measure {
    if described {
        Measure::DescribedRowHeight
    } else {
        Measure::SingleRowHeight
    }
}

pub fn form_measures_whole(
    modifier: bool,
    formed: bool,
    listed: bool,
    trailing_switch: bool,
    kind: &str,
    info: bool,
) -> bool {
    modifier
        || formed && (listed || trailing_switch)
        || (kind == "actions" && listed)
        || matches!(kind, "note" | "status" | "line" | "box" | "integration")
        || (info && matches!(kind, "text" | "heading"))
}

pub const fn form_trailing_switch(formed: bool, count: u32, starts_with_switch: bool) -> bool {
    formed && count == 1 && starts_with_switch
}

pub const fn form_row_across(
    horizontal: bool,
    compact: bool,
    stacks: bool,
    trailing_switch: bool,
) -> bool {
    horizontal && (trailing_switch || !(compact && stacks))
}

pub const fn form_child_track(kind: NodeKind, columns: u32) -> (u32, bool, i32) {
    if matches!(kind, NodeKind::Note) {
        (columns, true, 0)
    } else {
        (1, false, -1)
    }
}

pub const fn form_child_kind(parent: Look, child: Look, kind: NodeKind) -> NodeKind {
    if matches!(
        (parent, child, kind),
        (Look::FormRow, Look::Tag(TagTone::Muted), NodeKind::Info)
    ) {
        NodeKind::Note
    } else {
        kind
    }
}

pub const fn row_needs_stack(room: u32, fixed: u32, gap: u32, min_text: u32) -> bool {
    room.saturating_sub(fixed).saturating_sub(gap) < min_text
}

pub struct RowMeasure {
    pub room: u32,
    pub gap: u32,
    pub min_text: u32,
}

pub(super) const fn compact_form_gap(
    layout: &LayoutSpec,
    look: Look,
    compact: bool,
    drawn: &DrawnValues,
) -> Option<Spacing> {
    if compact
        && matches!(layout.compact, Compact::Stack)
        && matches!(look, Look::FormRow)
        && layout.line_gap.is_none()
    {
        drawn.form_rows_stack
    } else {
        None
    }
}

pub(super) const fn flow_gaps(
    layout: &LayoutSpec,
    look: Look,
    axis: Axis,
    drawn: &DrawnValues,
) -> (Option<u32>, Option<Gap>) {
    let main = match (look, axis) {
        // The gap of a status banner's look stands between its glyph, text and button along
        // the row; the lines of a stacked status banner stand the gap it declares.
        (Look::StatusBanner, Axis::Vertical) => None,
        (Look::Actions, Axis::Vertical) => Some(drawn.layouts.actions_gap_block),
        _ => match drawn.look_box(look) {
            Some(boxed) => boxed.gap,
            None => None,
        },
    };
    let line = match layout.line_gap {
        Some(name) => Some(Gap::Space(name)),
        None if matches!(look, Look::Actions) => Some(Gap::Drawn(match axis {
            Axis::Horizontal => drawn.layouts.actions_gap_block,
            Axis::Vertical => drawn.layouts.actions_gap_inline,
        })),
        None => None,
    };
    (main, line)
}

pub struct RowRoom {
    pub width: u32,
    pub formed: bool,
}

/// The room left inside a row's drawn inset and border, before any named inner padding.
/// A flush row without a form keeps the whole width.
pub fn row_room(node: &TreeNode, compact: bool, outer: u32, drawn: &DrawnValues) -> RowRoom {
    let formed = matches!(
        node.look,
        Look::FormRow | Look::ReadRow | Look::WindowRow | Look::ShortcutRow | Look::RuleRow
    );
    let inset = drawn
        .look_box(node.look)
        .map_or(drawn.card.padding_inline, |look| look.padding_inline);
    RowRoom {
        width: if container_hints(node, compact, drawn).flush && !formed {
            outer
        } else {
            outer.saturating_sub(2 * (inset + drawn.card.border_width))
        },
        formed,
    }
}

pub fn window_tag_wrap_start(
    says: &TreeNode,
    compact: bool,
    measured: RowMeasure,
    fixed: impl FnOnce() -> u32,
) -> Option<usize> {
    if compact && row_needs_stack(measured.room, fixed(), measured.gap, measured.min_text) {
        says.children
            .iter()
            .position(|part| matches!(part.look, Look::Tag(_)))
    } else {
        None
    }
}

pub fn responsive_row_stacks(
    compact: bool,
    look: Look,
    form: Compact,
    measured: RowMeasure,
    fixed: impl FnOnce() -> u32,
    first_cluster: impl FnOnce() -> u32,
) -> bool {
    compact
        || (matches!(look, Look::WindowRow) || matches!(form, Compact::Stack | Compact::Wrap))
            && row_needs_stack(
                measured.room,
                fixed()
                    + if look == Look::WindowRow {
                        first_cluster()
                    } else {
                        0
                    },
                measured.gap,
                measured.min_text,
            )
}

/// Whether the wide form of `node`, `width` wide, puts its parts under its title: a row on one line
/// that is narrower than its [`stack_width`]. The compact form stacks the row already. [`solve`] and
/// a library that lays the row out natively both ask here.
pub fn row_turns(node: &TreeNode, table: &impl TranslationTable, width: u32) -> bool {
    let axis = node.layout.axis;
    axis == Axis::Horizontal
        && row_form(axis, &node.layout, stack_width(node, table), width) == RowForm::Stacked
}

pub fn compact_auto_grid(
    rule: Option<(Measure, u32)>,
    compact: bool,
    children: usize,
    room: u32,
) -> Option<(usize, u32)> {
    (matches!(rule, Some((_, u32::MAX))) && compact && children > 1).then(|| {
        let viewport = Viewport {
            size: Size {
                width: room,
                height: 0,
            },
            compact,
        };
        (
            crate::preferences::pages::areas::board_layout(viewport, children).columns,
            room,
        )
    })
}

pub fn titleless_control(node: &TreeNode, in_area_card: bool) -> bool {
    node.kind == NodeKind::TextField
        || node.kind == NodeKind::Choice
            && (in_area_card || node.id == crate::preferences::pages::nav::selector_id())
}

pub fn checkbox_geometry(control_radius: f64, indicator: f64) -> (f64, f64) {
    (control_radius / 2.0, indicator - 2.0)
}

pub fn rule_tile_size(icon: f64, tight_spacing: f64) -> f64 {
    icon + 2.0 * tight_spacing
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowRowForm {
    Inline,
    StackedWithIndent,
}

pub const fn window_row_form(compact: bool) -> WindowRowForm {
    if compact {
        WindowRowForm::StackedWithIndent
    } else {
        WindowRowForm::Inline
    }
}
