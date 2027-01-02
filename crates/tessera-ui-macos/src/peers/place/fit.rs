// SPDX-License-Identifier: GPL-3.0-or-later
//! How a placed child fits its stack: its height in a row, the insets and margin it stays inside, its stretch and its share of the extent.

use super::*;

impl AppKitPeer {
    /// Gives `view` the room the core solves for it in `stack`. Across the stack: the whole
    /// extent inside its insets when the stack stretches its children. Along it: an equal part
    /// of what the other children leave when the node is a part (`SizeRule::Fill`) of a stack
    /// whose parts share its extent (`ContainerHint::shares`). A margin stands outside the
    /// frame, on every side, and inside the end of the stack.
    pub(super) fn fit(&self, view: &NSView, stack: &NSStackView) {
        let scene = self.scene.borrow();
        let parent = self.parent.as_ref();
        // The segmented control keeps the width of its segments, unless they share its line, and a
        // button in a column its own width, as the core frames them, unless its node spans it.
        let column = stack.orientation() == NSUserInterfaceLayoutOrientation::Vertical;
        let across = parent.is_some_and(|parent| scene.fills.contains(parent))
            && !(column && self.kind == NodeKind::Button && !self.spans)
            && view
                .downcast_ref::<super::super::segmented::Segments>()
                .is_none_or(|segments| segments.shares_line());
        let share = parent
            .is_some_and(|parent| scene.sharing.contains(parent))
            .then(|| scene.shares.get(&self.id).copied())
            .flatten();
        // Another `Fill` part of the stack, with its margin: `Fill` parts are equal.
        let other = stack
            .arrangedSubviews()
            .iter()
            .filter(|sibling| matches!(share, Some((_, None))) && **sibling != *view)
            .find_map(|sibling| {
                let (id, _) = scene.views.iter().find(|(_, seen)| **seen == sibling)?;
                match scene.shares.get(id) {
                    Some((margin, None)) => Some((sibling, *margin)),
                    _ => None,
                }
            });
        // A line of a column that takes the room (the text of a banner) wraps where that room
        // ends: it stretches before the text beside the column, as a note that fills does.
        let fills_line = column
            && across
            && self.kind == NodeKind::Note
            && parent.is_some_and(|parent| matches!(scene.shares.get(parent), Some((_, None))));
        if fills_line && let Native::Titled { outer, label, .. } = &self.native {
            outer.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultLow - 1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
            label.setContentHuggingPriority_forOrientation(
                251.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
            label.setContentCompressionResistancePriority_forOrientation(
                NSLayoutPriorityDefaultLow - 2.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        drop(scene);
        self.fit_hug(view, stack, across);
        self.fit_inside(view, stack);
        if !across && share.is_none() {
            return;
        }
        if across {
            self.fit_across(view, stack);
        }
        if let Some((_, fraction)) = share {
            self.fit_share(view, stack, fraction, other);
        }
    }

    /// Keeps a child of a row that is not stretched as high as it is, against the pins of the row.
    pub(super) fn fit_hug(&self, view: &NSView, stack: &NSStackView, across: bool) {
        // A child of a row that is not stretched stays as high as it is: the row's pins at its
        // top and foot (750) tie with the child's own hugging (750) and would stretch it to the
        // height of its tallest sibling, where the core centres it. A stack holds its edges at
        // its own hugging priority, not at its content's.
        if stack.orientation() == NSUserInterfaceLayoutOrientation::Horizontal && !across {
            let orientation = NSLayoutConstraintOrientation::Vertical;
            let held = NSLayoutPriorityDefaultHigh + 1.0;
            let slot = self.slot();
            if let Some(inner) = view.downcast_ref::<NSStackView>() {
                if inner.huggingPriorityForOrientation(orientation) < held {
                    inner.setHuggingPriority_forOrientation(held, orientation);
                }
            } else if let Some(inner) = slot
                .as_ref()
                .filter(|_| view.downcast_ref::<NSBox>().is_some())
                .and_then(|slot| slot.stack(self.region))
            {
                // A box has no size of its own to hug with: the stack it holds keeps its rows.
                if inner.huggingPriorityForOrientation(orientation) < held {
                    inner.setHuggingPriority_forOrientation(held, orientation);
                }
            } else if view.contentHuggingPriorityForOrientation(orientation) < held {
                view.setContentHuggingPriority_forOrientation(held, orientation);
            }
        }
    }

    /// Holds a child inside the insets of its stack and its margin, and centres a node the core
    /// centres, under the cap it declares.
    pub(super) fn fit_inside(&self, view: &NSView, stack: &NSStackView) {
        let horizontal = stack.orientation() == NSUserInterfaceLayoutOrientation::Horizontal;
        let insets = stack.edgeInsets();
        let margin = f64::from(self.margin);
        view.setTranslatesAutoresizingMaskIntoConstraints(false);
        // Across its axis a child stays inside the insets of the stack (and its margin). AppKit
        // only wishes for those insets (at the stack's hugging priority), so a short child beside
        // a tall one would leave the extent of the stack undetermined between the two.
        let (start, end) = if horizontal {
            (
                view.topAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &stack.topAnchor(),
                        insets.top + margin,
                    ),
                stack
                    .bottomAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &view.bottomAnchor(),
                        insets.bottom + margin,
                    ),
            )
        } else {
            (
                view.leftAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &stack.leftAnchor(),
                        insets.left + margin,
                    ),
                stack
                    .rightAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &view.rightAnchor(),
                        insets.right + margin,
                    ),
            )
        };
        widgets::activate(&[start, end]);
        // Along a stack a margin stands before the first child too, as `solve` insets its frame;
        // the end and the space between siblings are held elsewhere.
        if margin > 0.0 {
            let before = if horizontal {
                view.leadingAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &stack.leadingAnchor(),
                        insets.left + margin,
                    )
            } else {
                view.topAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &stack.topAnchor(),
                        insets.top + margin,
                    )
            };
            before.setActive(true);
        }
        if margin > 0.0 {
            let end = if horizontal {
                stack
                    .trailingAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &view.trailingAnchor(),
                        insets.right + margin,
                    )
            } else {
                stack
                    .bottomAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(
                        &view.bottomAnchor(),
                        insets.bottom + margin,
                    )
            };
            end.setActive(true);
        }
        // The core's frame centres a node narrower than its room across a vertical flow
        // (`LayoutSpec::centered`): the picture of the spacing in the column of the page.
        if self.centered && !horizontal {
            let middle = view
                .centerXAnchor()
                .constraintEqualToAnchor(&stack.centerXAnchor());
            middle.setPriority(NSLayoutPriorityRequired - 1.0);
            middle.setActive(true);
            // The cap the core declares for the column: never wider than it, its own padding
            // added (the cap is the width of what the padding holds).
            if let Some(cap) = self.max_width {
                let own = self.slot().map_or(0.0, |slot| {
                    slot.stack(self.region).map_or(0.0, |own| {
                        let own = own.edgeInsets();
                        own.left + own.right
                    })
                });
                view.widthAnchor()
                    .constraintLessThanOrEqualToConstant(f64::from(self.table.metric(cap)) + own)
                    .setActive(true);
            }
        }
    }

    /// A node stretched to a height that is not its own holds its children at their own heights,
    /// the room left at its foot (the core's rule): the stack that holds them (inside the box of a
    /// card) hugs them less than any of them hugs its content. A list whose rows scroll keeps that
    /// room under its foot, past the rows.
    fn leave_room_at_foot(&self, view: &NSView) {
        let Some(slot) = self.slot() else { return };
        let inner = match &slot {
            Slot::Scrolled { .. } => view.downcast_ref::<NSStackView>(),
            _ => slot.stack(self.region),
        };
        if let Some(inner) = inner {
            inner.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultLow - 1.0,
                NSLayoutConstraintOrientation::Vertical,
            );
        }
    }

    /// Stretches a child across its stack to the room the stack has, under the cap of its node.
    pub(super) fn fit_across(&self, view: &NSView, stack: &NSStackView) {
        let horizontal = stack.orientation() == NSUserInterfaceLayoutOrientation::Horizontal;
        let insets = stack.edgeInsets();
        let margin = f64::from(self.margin);
        if horizontal {
            self.leave_room_at_foot(view);
        }
        // A text stretched across a column takes the width of that column: its wish to stay
        // as wide as it draws (252, `titled`) is for a text in a line, and would hold the
        // column, and the part of the split it stands in, to the width of that text.
        if !horizontal
            && let Native::Titled {
                label, text: true, ..
            } = &self.native
        {
            label.setContentHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultLow - 1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        // The words of a column wrap in it: a control beside the column keeps its own text first
        // (`ButtonCompressionResistance`). A text of named lines keeps the width of its line.
        if !horizontal
            && self.kind == NodeKind::Info
            && let Some(label) = view.downcast_ref::<objc2_app_kit::NSTextField>()
            && label.maximumNumberOfLines() == 0
        {
            label.setContentCompressionResistancePriority_forOrientation(
                NSLayoutPriorityDefaultLow + 2.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        let (extent, room, inset) = if horizontal {
            (
                view.heightAnchor(),
                stack.heightAnchor(),
                insets.top + insets.bottom,
            )
        } else {
            (
                view.widthAnchor(),
                stack.widthAnchor(),
                insets.left + insets.right,
            )
        };
        let offset = -(inset + 2.0 * margin);
        // A stretched child takes the room, but the cap its node declares wins over the
        // stretch; the child stays inside the room. A picture holds the size it is drawn at,
        // and a node that rests at its width (`rests`) holds the width of its box: their
        // stretch only wishes, so that the many stretches of the content (`Required - 1`) do
        // not pull the column they stand in down to that width.
        let size = extent.constraintEqualToAnchor_constant(&room, offset);
        size.setPriority(
            if self.rests || view.downcast_ref::<NSImageView>().is_some() {
                NSLayoutPriorityDefaultHigh
            } else {
                NSLayoutPriorityRequired - 1.0
            },
        );
        widgets::activate(&[
            size,
            extent.constraintLessThanOrEqualToAnchor_constant(&room, offset),
        ]);
        if margin > 0.0 {
            let start = if horizontal {
                view.topAnchor()
                    .constraintEqualToAnchor_constant(&stack.topAnchor(), insets.top + margin)
            } else {
                view.leadingAnchor()
                    .constraintEqualToAnchor_constant(&stack.leadingAnchor(), insets.left + margin)
            };
            start.setActive(true);
        }
    }

    /// Gives a part of a stack whose parts share its extent its share: its fraction, or what the
    /// other children leave, equal to the other `Fill` part `other`.
    pub(super) fn fit_share(
        &self,
        view: &NSView,
        stack: &NSStackView,
        fraction: Option<(u16, std::num::NonZeroU16)>,
        other: Option<(Retained<NSView>, u32)>,
    ) {
        let horizontal = stack.orientation() == NSUserInterfaceLayoutOrientation::Horizontal;
        let insets = stack.edgeInsets();
        let margin = f64::from(self.margin);
        let along = |of: &NSView| {
            if horizontal {
                of.widthAnchor()
            } else {
                of.heightAnchor()
            }
        };
        // A fraction is a share of a width: in a column the core gives the node its width.
        if fraction.is_some() && !horizontal {
            return;
        }
        if let Some((numerator, denominator)) = fraction {
            let ratio = f64::from(numerator) / f64::from(denominator.get());
            let inset = if horizontal {
                insets.left + insets.right
            } else {
                insets.top + insets.bottom
            };
            let part = along(view).constraintEqualToAnchor_multiplier_constant(
                &along(stack),
                ratio,
                -(inset * ratio + 2.0 * margin),
            );
            part.setPriority(NSLayoutPriorityRequired - 1.0);
            part.setActive(true);
        } else {
            if !horizontal {
                self.leave_room_at_foot(view);
            }
            // A part grows into the room the other children leave, past the stack's own wish
            // to hug them, and its margin stays inside the end of the stack.
            let grow = along(view).constraintEqualToAnchor(&along(stack));
            grow.setPriority(NSLayoutPriorityDefaultLow + 1.0);
            let end = if horizontal {
                view.trailingAnchor()
                    .constraintLessThanOrEqualToAnchor_constant(
                        &stack.trailingAnchor(),
                        -(insets.right + margin),
                    )
            } else {
                view.bottomAnchor()
                    .constraintLessThanOrEqualToAnchor_constant(
                        &stack.bottomAnchor(),
                        -(insets.bottom + margin),
                    )
            };
            widgets::activate(&[grow, end]);
            if let Some((other, other_margin)) = other {
                along(view)
                    .constraintEqualToAnchor_constant(
                        &along(&other),
                        2.0 * (f64::from(other_margin) - margin),
                    )
                    .setActive(true);
            }
        }
    }
}
