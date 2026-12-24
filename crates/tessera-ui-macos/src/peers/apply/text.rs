// SPDX-License-Identifier: GPL-3.0-or-later
//! Applying the text of a node: its ink, lines, refusal, number parts, weight and wrap.

use super::*;
use crate::peers::helpers::{child, states_a_fact};

impl AppKitPeer {
    /// The text of the node: its ink, its lines, a refusal, the knob and box of a number, the weight and the wrap.
    pub(in crate::peers) fn apply_text(&self, node: &ResolvedNode) {
        // The ink the core declares for the text of the node: the system colour of its role.
        // A refusal below draws over it.
        if let Some(color) = child(node)
            .ink
            .or(states_a_fact(node).then_some(Color::Accent))
        {
            let label = match &self.native {
                Native::Titled { label, .. } => Some(label.clone()),
                Native::View(view) => view.downcast_ref::<NSTextField>().map(|l| l.retain()),
                _ => None,
            };
            if let Some(label) = label {
                label.setTextColor(Some(&super::super::helpers::system_color(color)));
            }
        }
        if let Some(lines) = child(node).lines {
            let label = match &self.native {
                Native::Titled { label, .. } => Some(label.clone()),
                Native::View(view) => view
                    .downcast_ref::<NSTextField>()
                    .map(|label| label.retain()),
                _ => None,
            };
            if let Some(label) = label {
                label.setMaximumNumberOfLines(isize::from(lines.get()));
                label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
                // A name of one line is as wide as its text: the column never takes the width
                // of a shorter title under it. A line that fills the row is cut at its tail
                // instead, so it never squeezes the parts beside it. In a row without room for all
                // it is cut too, before a tag beside it is.
                let priority = if child(node).size == SizeRule::Fill {
                    NSLayoutPriorityDefaultLow
                } else {
                    NSLayoutPriorityRequired - 2.0
                };
                label.setContentCompressionResistancePriority_forOrientation(
                    priority,
                    NSLayoutConstraintOrientation::Horizontal,
                );
            }
        }
        // A refusal is red: the drawn values' danger, on a native label. What a screen reader is
        // told of a change is the node's `live`, which the realizer hands to `announce`.
        let outcome = match &self.native {
            Native::View(view) => view
                .downcast_ref::<NSTextField>()
                .map(|label| label.retain()),
            // The line under a page that says what a button did is a note.
            Native::Titled { label, .. } if node.kind == NodeKind::Note => Some(label.clone()),
            _ => None,
        };
        if let Some(label) = outcome
            && node.level == Level::Failure
        {
            label.setTextColor(Some(&super::super::helpers::system_color(Color::Danger)));
        }
        if let Native::Number {
            outer,
            knob,
            field,
            stepper,
            ..
        } = &self.native
        {
            apply_number(
                knob.as_ref().map(|knob| &*knob.slider),
                stepper.as_deref(),
                field,
                node,
            );
            if let NodeState::Number(number) = &node.state {
                if let Some(knob) = knob {
                    // A titled row the core stacks in the compact form gives its parts a
                    // vertical container; read from the node, not the scene, which a first build
                    // fills after it. The wide form keeps the same container on one line.
                    let compact = node.compact
                        && node.row_captions
                        && matches!(
                            node.position,
                            Position::Container(hint) if hint.axis == Axis::Vertical
                        );
                    knob.width
                        .setConstant(f64::from(self.table.metric(number.knob_width(compact))));
                    // `.ctl { justify-content: flex-start }`: in a row the core stacks, the knob
                    // keeps its width and the box and the unit follow it; the rest of the line
                    // stays empty. On one line the knob takes the slack.
                    if outer.orientation() == NSUserInterfaceLayoutOrientation::Horizontal {
                        outer.setDistribution(if compact {
                            NSStackViewDistribution::GravityAreas
                        } else {
                            NSStackViewDistribution::Fill
                        });
                    }
                }
                let slot = self.parent_slot();
                if let Some(turning) = slot
                    .as_ref()
                    .and_then(|slot| slot.stack(self.region))
                    .and_then(|stack| stack.downcast_ref::<TurningStack>())
                    && turning.ivars().least.get() == 0.0
                {
                    turning
                        .ivars()
                        .least
                        .set(f64::from(number.side_by_side_width(&self.table)));
                }
            }
        }
        // A note that has no text now says nothing: the line the core keeps for a reason that
        // comes and goes is empty when the reason is gone.
        if node.text.is_none() && node.kind == NodeKind::Note {
            self.native.set_text("");
        }
        if let Some(text) = &node.text {
            if child(node).weight != Weight::Regular {
                let label = match &self.native {
                    Native::Titled { label, .. } => Some(label.clone()),
                    Native::View(view) => view
                        .downcast_ref::<objc2_app_kit::NSTextField>()
                        .filter(|field| !field.isEditable())
                        .map(|field| field.retain()),
                    _ => None,
                };
                if let Some(label) = label {
                    let size = label.font().map_or(0.0, |font| font.pointSize());
                    label.setFont(Some(&widgets::weighted_font(
                        size,
                        u32::from(child(node).weight.css()),
                    )));
                }
            }
            self.native.set_text(text);
            // A check box draws no text: the text is its name and its tooltip.
            if node.look == Look::Checkbox
                && let Native::View(view) = &self.native
                && let Some(check) = view.downcast_ref::<NSButton>()
            {
                check.setTitle(&NSString::new());
            }
        }
        if let Native::Titled { label, .. } = &self.native {
            wrap_text(label, node, &self.table);
        }
    }
}
