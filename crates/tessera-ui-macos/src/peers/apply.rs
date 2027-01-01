// SPDX-License-Identifier: GPL-3.0-or-later
//! Brings a peer's native object to the state a node declares.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, Message};
use objc2_app_kit::{
    NSAccessibility, NSBox, NSButton, NSColor, NSColorWell, NSControl, NSControlStateValueOff,
    NSControlStateValueOn, NSFontAttributeName, NSImageView, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultLow, NSLayoutPriorityRequired, NSLineBreakMode, NSPopUpButton,
    NSStackView, NSStackViewDistribution, NSStringDrawing, NSSwitch, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutDirection, NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSDictionary, NSEdgeInsets, NSString};
use tessera_ui::toolkit::component::{Level, Look, NodeKind, NodeState};
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::layout::{
    Align, Axis, Compact, SizeRule, TranslationTable, Weight, names_itself, segments_share_line,
};
use tessera_ui::toolkit::names::{Color, Spacing, Text};

use super::add_row::AddRowButton;
use super::board::{TurningStack, hint_of};
use super::chip::ChipButton;
use super::choice::{draw_choice_text, uses_item_from_menu};
use super::containers::configure_stack;
use super::native::{Native, Slot};
use super::number::apply_number;
use super::peer::AppKitPeer;
use super::recorder::Recorder;
use super::segmented::{Segment, Segments};
use super::target::ControlTarget;
use crate::peers::helpers::child;
use crate::preferences::widgets::fold::FoldRow;
use crate::preferences::widgets::{self};

mod controls;
mod look;
mod names;
mod text;

fn wrap_text(label: &NSTextField, node: &ResolvedNode, table: &impl TranslationTable) {
    let name = NSString::from_str("text-wrap-width");
    let held = label
        .constraints()
        .iter()
        .find(|constraint| constraint.identifier().as_deref() == Some(&*name));
    let Some((measure, font)) = child(node)
        .wrap_at
        .filter(|_| node.text.is_some())
        .zip(label.font())
    else {
        if let Some(constraint) = held {
            constraint.setActive(false);
        }
        return;
    };
    // The cap is in `ch`, as `max-width: 64ch`: the advance of the digit zero
    // in the font of the text, whatever the text says.
    let zero = NSString::from_str("0");
    // SAFETY: NSFontAttributeName takes an NSFont, retained for this measurement.
    let ch = unsafe {
        let attributes = NSDictionary::<NSString, AnyObject>::from_slices(
            &[NSFontAttributeName],
            &[AsRef::<AnyObject>::as_ref(&*font)],
        );
        zero.sizeWithAttributes(Some(&attributes)).width
    };
    let width = (ch * f64::from(table.metric(measure))).ceil();
    let constraint = held.unwrap_or_else(|| {
        let constraint = label
            .widthAnchor()
            .constraintLessThanOrEqualToConstant(width);
        constraint.setIdentifier(Some(&name));
        constraint
    });
    constraint.setConstant(width);
    constraint.setActive(true);
    // The line wraps where the room it is given ends, at the cap or before it (a narrow
    // column): its height follows the width the layout gives it, never the cap alone.
    label.setPreferredMaxLayoutWidth(0.0);
}
/// Shows the value and the enabled state of `node` in `view`, without the user's input.
fn apply_state(view: &NSView, node: &ResolvedNode) {
    if node.kind == NodeKind::Entry
        && let Some(field) = view.downcast_ref::<NSTextField>()
    {
        let align = child(node).text_align;
        let rtl =
            field.userInterfaceLayoutDirection() == NSUserInterfaceLayoutDirection::RightToLeft;
        field.setAlignment(match (align, rtl) {
            (Align::Center, _) => NSTextAlignment::Center,
            (Align::End, false) | (Align::Start, true) => NSTextAlignment::Right,
            _ => NSTextAlignment::Left,
        });
    }
    if let Some(control) = view.downcast_ref::<NSControl>() {
        control.setEnabled(node.enabled);
    }
    let state = |on: bool| {
        if on {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        }
    };
    match &node.state {
        NodeState::Checked(on) => {
            if let Some(switch) = view.downcast_ref::<NSSwitch>() {
                switch.setState(state(*on));
            } else if let Some(button) = view.downcast_ref::<NSButton>() {
                button.setState(state(*on));
            }
        }
        NodeState::Text(text) => {
            if let Some(well) = view.downcast_ref::<NSColorWell>() {
                // An unchanged colour is not set again: the panel the well opened stays as is.
                if let Some(color) = super::controls::color_of_hex(text)
                    && super::controls::hex_of_color(&well.color()).as_deref() != Some(text)
                {
                    well.setColor(&color);
                }
            } else if let Some(field) = view.downcast_ref::<NSTextField>()
                && field.isEditable()
            {
                field.setStringValue(&NSString::from_str(text));
            }
        }
        // The knob and the box of a number are shown by `apply_number`.
        NodeState::Number(_) | NodeState::None => {}
    }
}

/// Whether `node` heads a column: a banner (or a radio) whose title stands in a band of its own
/// above the line under it (the core's rule). The band holds the space that line declares, so
/// the stack keeps it instead of closing the gap under the title.
fn heads_a_column(node: &ResolvedNode) -> bool {
    matches!(node.kind, NodeKind::Banner | NodeKind::Radio)
        && node.text.is_some()
        && hint_of(node).is_some_and(|hint| hint.axis == Axis::Vertical)
}

/// The buttons under `view`, in the order they are drawn.
pub(super) fn radio_buttons(view: &NSView, out: &mut Vec<Retained<NSButton>>) {
    for child in view.subviews() {
        if let Some(button) = child.downcast_ref::<NSButton>() {
            out.push(button.retain());
        } else {
            radio_buttons(&child, out);
        }
    }
}

impl AppKitPeer {
    /// Applies what the node says: text, the structure of its stack and the card values.
    pub(super) fn apply(&self, node: &ResolvedNode) {
        self.apply_structure(node);
        self.apply_stack(node);
        self.apply_text(node);
        self.apply_names(node);
        self.apply_controls(node);
        self.apply_look(node);
    }

    /// The lead, divider and rule of the node, its monitor picture, fold header, segment, row span
    /// and the share of its siblings it declares.
    pub(super) fn apply_structure(&self, node: &ResolvedNode) {
        self.lead.set(child(node).lead);
        self.text_role.set(child(node).text);
        self.divider.set(child(node).ruled);
        self.divider_pad.set(child(node).divider_pad);
        self.rule_inside.set(node.drawn.look_top(node.look) > 0);
        self.space_before();
        if let Some(topology) = node.monitor_topology.as_ref()
            && let Some(view) = self
                ._owner
                .as_ref()
                .and_then(|owner| owner.downcast_ref::<super::card::TopologyView>())
        {
            view.update(
                node,
                node.preview
                    .as_ref()
                    .map_or_else(|| topology.aspect(), |frame| frame.aspect),
            );
        }

        // The header of a fold draws its own title, note and open state, so the generic text
        // and state below never reach the header labels.
        if let Some((fold, _)) = self
            ._owner
            .as_ref()
            .and_then(|owner| owner.downcast_ref::<(FoldRow, Retained<ControlTarget>)>())
        {
            fold.show(
                node.text.as_deref().unwrap_or_default(),
                node.summary.as_deref().unwrap_or_default(),
                node.state == NodeState::Checked(true),
                // The note stands under the title once the window turns compact, when the
                // node says its parts stack.
                node.compact && child(node).compact == Compact::Stack,
            );
        }
        // A chip of a segmented control gives its segment the letter, selection and enabled
        // state of its node.
        if let Native::View(view) = &self.native
            && let Some(segment) = view.downcast_ref::<Segment>()
        {
            segment.show(
                node.text.as_deref().unwrap_or_default(),
                node.state == NodeState::Checked(true),
                node.enabled,
                match child(node).size {
                    SizeRule::AtLeast(least) => f64::from(self.table.metric(least)),
                    _ => 0.0,
                },
            );
        }
        if let Native::View(view) = &self.native
            && let Some(segments) = view.downcast_ref::<Segments>()
        {
            segments.share_line(segments_share_line(&node.layout, node.look, node.compact));
        }
        // A part of a row that turns by its width tells the row whether it spans the compact line.
        if let Some(Slot::Stack(stack) | Slot::Titled(stack)) = self.parent_slot()
            && let Some(turning) = stack.downcast_ref::<TurningStack>()
            && let Some(view) = self.host_view()
        {
            turning.declare_span(&view, node);
        }
        // A node that is a part of what its siblings leave (`SizeRule::Fill` or
        // `SizeRule::Fraction`) and one that stays at the foot of its list are placed as such.
        {
            let mut scene = self.scene.borrow_mut();
            match child(node).size {
                SizeRule::Fill => {
                    scene.shares.insert(self.id.clone(), (node.margin, None));
                }
                SizeRule::Fraction(numerator, denominator) => {
                    scene.shares.insert(
                        self.id.clone(),
                        (node.margin, Some((numerator, denominator))),
                    );
                }
                _ => {
                    scene.shares.remove(&self.id);
                }
            }
            if child(node).sticky {
                scene.sticky.insert(self.id.clone());
            } else {
                scene.sticky.remove(&self.id);
            }
        }
    }

    /// The stack of the node: its spacing, its turning row, what it fills and the dimmed flow.
    pub(super) fn apply_stack(&self, node: &ResolvedNode) {
        if let Some(
            Slot::Stack(stack)
            | Slot::Titled(stack)
            | Slot::Headed(stack)
            | Slot::Split { detail: stack, .. }
            | Slot::Scrolled { rows: stack, .. },
        ) = self.slot()
        {
            let fills = configure_stack(&stack, node, &self.table);
            if self.scene.borrow().described.contains(&self.id) {
                stack.setDistribution(NSStackViewDistribution::Fill);
            }
            // The body of a fold keeps, past its padding, the room for the line above its first
            // child (`AppKitPeer::under_header`).
            if let Some(room) = self.scene.borrow().heads.get(&self.id) {
                let mut insets = stack.edgeInsets();
                insets.top += room;
                stack.setEdgeInsets(insets);
            }
            // The line beside a radio that declares an inset starts under its title, past the
            // round control; the stack above has just set its insets anew.
            if let Some(inset) = self.note_inset()
                && let Native::Titled { outer, .. } = &self.native
            {
                outer.setEdgeInsets(NSEdgeInsets {
                    top: 0.0,
                    left: f64::from(self.table.metric(inset)),
                    bottom: 0.0,
                    right: 0.0,
                });
            }
            // A titled row that wraps turns vertical when its room is under what its number
            // asks to keep the title, the knob and the box on one line (the core's rule). It
            // places its title itself, in the columns the node declares.
            if let Some(turning) = stack.downcast_ref::<TurningStack>() {
                turning.ivars().turns.set(
                    node.text.is_some()
                        && child(node).wraps
                        && hint_of(node).is_some_and(|hint| hint.axis == Axis::Horizontal),
                );
                turning.ivars().lines.set(
                    node.compact
                        && child(node).compact == Compact::Wrap
                        && hint_of(node).is_some_and(|hint| hint.wrap),
                );
                turning.ivars().titled.set(node.text.is_some());
                turning.ivars().layout.set(node.layout);
                turning
                    .ivars()
                    .axis
                    .set(hint_of(node).map_or(Axis::Vertical, |hint| hint.axis));
                // The row of the choice the reader made wears the fill the node declares.
                turning.set_fill(
                    child(node)
                        .selected_fill
                        .filter(|_| node.state == NodeState::Checked(true)),
                );
                turning.setNeedsLayout(true);
            } else if let (Some(Slot::Titled(_)), Native::Titled { label, .. }) =
                (self.slot(), &self.native)
            {
                // The title of a group stands over its list (`.group>h3 { margin: 0 0 8px }`).
                // A banner that heads a column keeps the gap the line under its title declares.
                let gap = if heads_a_column(node) {
                    let asked = stack.customSpacingAfterView(label);
                    if asked < 0.0 { 0.0 } else { asked }
                } else if stack.orientation() == NSUserInterfaceLayoutOrientation::Vertical
                    && node.kind == NodeKind::Group
                {
                    f64::from(self.table.spacing(Spacing::Heading))
                } else {
                    0.0
                };
                stack.setCustomSpacing_afterView(gap, label);
            }
            let stacked = child(node).compact == Compact::Stack
                && matches!(node.position, Position::Container(hint) if hint.axis == Axis::Vertical);
            let sharing = hint_of(node).is_some_and(|hint| hint.shares);
            let mut scene = self.scene.borrow_mut();
            let scene = &mut *scene;
            for (set, on) in [
                (&mut scene.fills, fills),
                (&mut scene.stacked, stacked),
                (&mut scene.sharing, sharing),
            ] {
                if on {
                    set.insert(self.id.clone());
                } else {
                    set.remove(&self.id);
                }
            }
        }
        // A flow the tree dims draws its title and cards at the dimmed opacity, as a stack does.
        if let Some(Slot::Wrapped { .. }) = self.slot()
            && let Some(outer) = self.native.outer()
        {
            outer.setAlphaValue(if node.dimmed {
                node.drawn.dimmed_opacity
            } else {
                1.0
            });
        }
    }
}
