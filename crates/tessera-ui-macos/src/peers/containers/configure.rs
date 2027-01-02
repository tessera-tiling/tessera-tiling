// SPDX-License-Identifier: GPL-3.0-or-later
//! How a stack is configured from its node: axis, spacing, alignment, insets, the caption width it shares and the column under a heading.

use super::*;

/// Gives the title of a number the width of the title of the number placed before it in
/// `stack`, so the boxes of the numbers of one column start at the same place.
pub(in crate::peers) fn share_caption_width(
    stack: &NSStackView,
    outer: &NSStackView,
    caption: &NSTextField,
    hold: f32,
) {
    let earlier = stack.arrangedSubviews().into_iter().find_map(|view| {
        let line = view.downcast_ref::<NSStackView>()?;
        let parts = line.arrangedSubviews();
        let titled =
            parts.len() >= 3 && parts.objectAtIndex(1).downcast_ref::<NSSlider>().is_some();
        let first = parts.firstObject()?.downcast::<NSTextField>().ok()?;
        (titled && line != outer).then_some(first)
    });
    if let Some(earlier) = earlier {
        // A title keeps its words on one line: the wider one holds its width and the narrower
        // one grows to it.
        for title in [caption, &*earlier] {
            title.setContentCompressionResistancePriority_forOrientation(
                hold,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        let same = caption
            .widthAnchor()
            .constraintEqualToAnchor(&earlier.widthAnchor());
        same.setPriority(NSLayoutPriorityDefaultHigh);
        same.setActive(true);
    }
}

/// Whether `node` is a banner that stands over its title and the line under it and is led by a
/// glyph: the glyph is beside the column, not a part of it.
pub(super) fn headed_column(node: &ResolvedNode) -> bool {
    node.kind == NodeKind::Banner
        && node.symbol.is_some()
        && node.text.is_some()
        && hint_of(node).is_some_and(|hint| hint.axis == Axis::Vertical)
}

/// Turns the structure names of `node` into the stack that holds its children. Answers whether
/// the children stretch across the axis of the stack (`Align::Stretch`): the stack keeps them on
/// its leading or top edge and the peers of the children that stretch take its extent as they
/// are placed.
/// A node the tree dims (a rule that is off) draws what it holds at the opacity of its drawn
/// values.
pub(in crate::peers) fn configure_stack(
    stack: &NSStackView,
    node: &ResolvedNode,
    table: &AppKitTable,
) -> bool {
    // AppKit places nodes with stacks; a frame is for a library with no container.
    let Some(hint) = hint_of(node) else {
        return false;
    };
    let vertical = hint.axis == Axis::Vertical;
    stack.setOrientation(if vertical {
        NSUserInterfaceLayoutOrientation::Vertical
    } else {
        NSUserInterfaceLayoutOrientation::Horizontal
    });
    // A text over its room stands where the core puts it on its line.
    let align = match child_form(&node.layout, node.compact).text_align {
        Align::Center if vertical && node.text.is_some() => Align::Center,
        _ => hint.align,
    };
    stack.setAlignment(match (vertical, align) {
        (true, Align::Start) => NSLayoutAttribute::Leading,
        (true, Align::Center) => NSLayoutAttribute::CenterX,
        (true, Align::End) => NSLayoutAttribute::Trailing,
        (true, Align::Stretch) => NSLayoutAttribute::Leading,
        (false, Align::Start) => NSLayoutAttribute::Top,
        (false, Align::Center) => NSLayoutAttribute::CenterY,
        (false, Align::End) => NSLayoutAttribute::Bottom,
        (false, Align::Stretch) => NSLayoutAttribute::Top,
    });
    stack.setSpacing(hint.drawn_gap.map_or_else(
        || hint.gap.map_or(0.0, |name| f64::from(table.spacing(name))),
        f64::from,
    ));
    // A row is as high as its children, above the pins of the card around it (250): the room
    // under it stays under it and no second layout fits the card.
    if !vertical {
        stack.setHuggingPriority_forOrientation(
            NSLayoutPriorityDefaultHigh,
            NSLayoutConstraintOrientation::Vertical,
        );
        stack.setHuggingPriority_forOrientation(249.0, NSLayoutConstraintOrientation::Horizontal);
    }
    // The children that share the row out ask for it as they are applied.
    stack.setDistribution(NSStackViewDistribution::GravityAreas);
    let rtl = stack.userInterfaceLayoutDirection() == NSUserInterfaceLayoutDirection::RightToLeft;
    let (left, top, right, bottom) = stack_padding(table, node.kind, hint.pad, rtl);
    // The glyph that leads a column of text takes the start of the stack; the column stands
    // after it, as the core places it. A status card keeps that room for its level too.
    let led_card =
        node.kind == NodeKind::Card && node.look == Look::StatusBanner && node.symbol.is_some();
    let lead = if headed_column(node) || led_card {
        if node.look == Look::StatusBanner {
            table.metric(Measure::IconSide) + node.drawn.banner_icon_gap
        } else {
            table.metric(Measure::IconSide) + hint.gap.map_or(0, |name| table.spacing(name))
        }
    } else {
        0
    };
    let (left, right) = if rtl {
        (left, right + lead)
    } else {
        (left + lead, right)
    };
    // A row centres its children on the middle of its frame, not of the room inside its insets:
    // with more room above than below, that doubles the difference. Such a row keeps its
    // children at the top of the room instead.
    // shortcut: children of unequal heights stand at the top, not centred; upgrade if a row
    // with a top inset ever holds children of different heights.
    if !vertical && top != bottom && hint.align == Align::Center {
        stack.setAlignment(NSLayoutAttribute::Top);
    }
    stack.setEdgeInsets(NSEdgeInsets {
        top: f64::from(top),
        left: f64::from(left),
        bottom: f64::from(bottom),
        right: f64::from(right),
    });
    stack.setAlphaValue(if node.dimmed {
        node.drawn.dimmed_opacity
    } else {
        1.0
    });
    // The glyph of a banner's level leads a banner that runs in a line only; in a column the
    // core gives it no room.
    if node.kind == NodeKind::Banner
        && let Some(glyph) = stack
            .arrangedSubviews()
            .iter()
            .find_map(|view| view.downcast::<NSImageView>().ok())
    {
        glyph.setHidden(vertical);
    }
    hint.align == Align::Stretch
}

fn stack_padding(
    table: &AppKitTable,
    kind: NodeKind,
    pad: Option<Inset>,
    rtl: bool,
) -> (u32, u32, u32, u32) {
    // A card's room is the `DrawnValues::card` padding its view pins the stack at, not the hint's.
    // Each edge as (left, top, right, bottom); a start inset stands on the leading edge of the
    // stack's own layout direction only.
    match pad.filter(|_| kind != NodeKind::Card) {
        None => (0, 0, 0, 0),
        Some(Inset::Space(name)) => {
            let by = table.spacing(name);
            // The page keeps the prototype's block padding above its groups, not the wider
            // side space (`pad`): the first group stands on the prototype line.
            let top = if kind == NodeKind::Page {
                table.shell_frame(ShellFrame::PageBlock)
            } else {
                by
            };
            (by, top, by, by)
        }
        Some(Inset::Metric(name)) => {
            let by = table.metric(name);
            (by, by, by, by)
        }
        Some(Inset::Drawn { inline, block, top }) => (inline, block + top, inline, block),
        Some(Inset::Start(name)) => {
            let by = table.spacing(name);
            if rtl { (0, 0, by, 0) } else { (by, 0, 0, 0) }
        }
    }
}

#[cfg(test)]
#[path = "switch_hint.rs"]
mod switch_hint;
