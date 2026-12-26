// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a child stands in a slot of its parent: the description column of a titled row, the button line, the stack of a slot, the unit line of a number, the column of a radio and the row of a recorder.

use super::*;

impl AppKitPeer {
    /// The description of a titled row on one line: it stands under the title, one column with it
    /// that takes the room the trailing parts leave (the core's rule). `false` when the node has
    /// no view to place.
    pub(super) fn place_description(&self, stack: &NSStackView, native: &Native) -> bool {
        let Some(view) = native.outer() else {
            return false;
        };
        let first = stack.arrangedSubviews().firstObject();
        let column = match first.as_ref().and_then(|v| v.downcast_ref::<NSStackView>()) {
            Some(column) => column.retain(),
            None => {
                let column = stack::stack(
                    MainThreadMarker::from(stack),
                    stack::Axis::Vertical,
                    // The core's gap between the line of the title and its description.
                    f64::from(self.table.spacing(Spacing::RowDescription)),
                );
                stack.insertArrangedSubview_atIndex(&column, 0);
                // As any child of the row, it stays the padding above and under it: AppKit
                // only wishes for the insets, beside the least height of the row.
                let insets = stack.edgeInsets();
                widgets::activate(&[
                    column
                        .topAnchor()
                        .constraintGreaterThanOrEqualToAnchor_constant(
                            &stack.topAnchor(),
                            insets.top,
                        ),
                    stack
                        .bottomAnchor()
                        .constraintGreaterThanOrEqualToAnchor_constant(
                            &column.bottomAnchor(),
                            insets.bottom,
                        ),
                ]);
                // The column grows into what the parts leave, past the stack's own
                // wish to hug its views.
                let grow = column
                    .widthAnchor()
                    .constraintEqualToAnchor(&stack.widthAnchor());
                grow.setPriority(NSLayoutPriorityDefaultLow);
                grow.setActive(true);
                // The column is the one view that stretches, so the parts after it
                // trail at the end of the row as the core frames them.
                stack.setDistribution(NSStackViewDistribution::Fill);
                if let Some(row) = &self.parent {
                    self.scene.borrow_mut().described.insert(row.clone());
                }
                column.setContentHuggingPriority_forOrientation(
                    1.0,
                    NSLayoutConstraintOrientation::Horizontal,
                );
                // The two lines are one block, centred on the height of the row (the
                // core's rule): the column keeps its own height, not the row's, which
                // the 750 pins of the stack's insets would give it.
                column.setHuggingPriority_forOrientation(
                    NSLayoutPriorityDefaultHigh + 1.0,
                    NSLayoutConstraintOrientation::Vertical,
                );
                if let Some(label) = first {
                    column.addArrangedSubview(&label);
                }
                column
            }
        };
        // The column takes the room, and the description stands in it as wide as its text, up to
        // its cap: the text does not hold the column to its own width, so the parts after it
        // keep theirs (250).
        if let Native::Titled { outer, .. } = native {
            outer.setHuggingPriority_forOrientation(
                NSLayoutPriorityDefaultLow - 1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        stack::add_wide(&column, view);
        true
    }

    /// A button of a dialog that ends its title line with its buttons, at the end its parent declares.
    pub(super) fn place_in_button_line(&self, stack: &NSStackView, native: &Native) {
        if let (Some(view), Some(parent)) = (native.outer(), self.parent.as_ref()) {
            let mut scene = self.scene.borrow_mut();
            let end = scene.button_ends[parent];
            let line = scene.button_lines.entry(parent.clone()).or_insert_with(|| {
                let line =
                    stack::stack(MainThreadMarker::from(stack), stack::Axis::Horizontal, 0.0);
                stack.addArrangedSubview(&line);
                let insets = stack.edgeInsets();
                widgets::activate(&[
                    line.leadingAnchor()
                        .constraintEqualToAnchor_constant(&stack.leadingAnchor(), insets.left),
                    line.trailingAnchor()
                        .constraintEqualToAnchor_constant(&stack.trailingAnchor(), -insets.right),
                ]);
                line
            });
            if let Some(gap) = self.lead.get() {
                line.setSpacing(f64::from(self.table.spacing(gap)));
            }
            line.addView_inGravity(
                view,
                match end {
                    Align::Start | Align::Stretch => NSStackViewGravity::Leading,
                    Align::Center => NSStackViewGravity::Center,
                    Align::End => NSStackViewGravity::Trailing,
                },
            );
        }
    }

    /// A child in the stack its slot holds, at `index` among the views the core declares. `false`
    /// when it stands in the line of the previous view instead (the unit of a number).
    pub(super) fn place_in_slot(&self, native: &Native, slot: &Slot, index: usize) -> bool {
        let foot = match slot {
            Slot::Scrolled { sticky, .. } if self.scene.borrow().sticky.contains(&self.id) => {
                // The foot of the list shows once a child stays in it.
                sticky.setHidden(false);
                Some(&**sticky)
            }
            _ => None,
        };
        let hosted = self.host_view();
        if let (Some(view), Some(stack)) = (
            hosted.as_deref().or_else(|| native.outer()),
            foot.or_else(|| slot.stack(self.region)),
        ) {
            // In a row the core stacks, a child it keeps with the previous one (the unit
            // of a number) stands in the line of that view instead of under it.
            if self.keeps_with_previous
                && self
                    .parent
                    .as_ref()
                    .is_some_and(|parent| self.scene.borrow().stacked.contains(parent))
                && let Some(last) = stack.arrangedSubviews().lastObject()
            {
                // A control keeps the width the core gives it, knob or not: the unit stands
                // with it in a line of the two, not inside its own stack. A line already
                // made for a unit takes the next one.
                let line = match last.downcast::<NSStackView>() {
                    Ok(line) if !is_bare_box(&line) && !holds_knob(&line) => line,
                    Ok(own) => self.unit_line(stack, &own),
                    Err(control) => self.unit_line(stack, &control),
                };
                // The knob takes the slack of the line, never the unit.
                view.setContentHuggingPriority_forOrientation(
                    750.0,
                    objc2_app_kit::NSLayoutConstraintOrientation::Horizontal,
                );
                line.addArrangedSubview(view);
                return false;
            }
            let spaced = self
                .parent
                .as_ref()
                .is_some_and(|parent| self.scene.borrow().footer_spacers.contains(parent));
            // The label of a row is the first view in its stack; its children follow. A footer
            // held at the foot stands past the view that keeps the room over it.
            let leading = usize::from(spaced || matches!(slot, Slot::Titled(_)));
            // What the core stands before the title of its row (the picture of a Mouse
            // option) takes the start of the line, before the label.
            let at = if self.before_title {
                0
            } else {
                let before_spacer = self.parent.as_ref().is_some_and(|parent| {
                    spaced
                        && tessera_ui::preferences::pages::dialogs::anchored_footer(parent).as_ref()
                            != Some(&self.id)
                });
                (index + leading)
                    .saturating_sub(usize::from(before_spacer))
                    .min(stack.arrangedSubviews().len())
            };
            if self
                .parent
                .as_ref()
                .is_some_and(|parent| self.scene.borrow().trailing.contains(parent))
            {
                stack.addView_inGravity(view, NSStackViewGravity::Trailing);
            } else {
                stack
                    .insertArrangedSubview_atIndex(view, isize::try_from(at).unwrap_or(isize::MAX));
            }
            // A description right under the title of a stacked row stands the help gap
            // under it (`fit_title`).
            if at == leading
                && let Some(turning) = stack.downcast_ref::<super::super::board::TurningStack>()
                && self
                    .parent
                    .as_ref()
                    .is_some_and(|row| describes_row(row, &self.id, self.kind))
            {
                turning.ivars().described.set(true);
            }
            self.space_before();
            if let Native::Number {
                caption: Some(caption),
                outer,
                hold,
                ..
            } = native
            {
                share_caption_width(stack, outer, caption, *hold);
            }
            if self.kind == NodeKind::Header && matches!(slot, Slot::Split { .. }) {
                // The header of the window is a strip across it.
                view.setTranslatesAutoresizingMaskIntoConstraints(false);
                view.widthAnchor()
                    .constraintEqualToAnchor(&stack.widthAnchor())
                    .setActive(true);
            }
            // A part of a window column takes the column, whose height the window
            // gives: what it holds does not pull it shorter and the room left stays at
            // its foot, under the least hug of what it holds (a scroll view's 250).
            if matches!(slot, Slot::Split { .. })
                && self.scene.borrow().shares.contains_key(&self.id)
                && let Some(inner) = view.downcast_ref::<NSStackView>()
            {
                inner.setHuggingPriority_forOrientation(
                    NSLayoutPriorityDefaultLow - 1.0,
                    objc2_app_kit::NSLayoutConstraintOrientation::Vertical,
                );
            }
            self.fit(view, stack);
        }
        true
    }

    /// The menu of a recorder, in the row of the recorder right after it. `false` when the node
    /// has no view or no recorder.
    pub(super) fn place_after_recorder(&self, native: &Native) -> bool {
        let Some(view) = native.outer() else {
            return false;
        };
        let scene = self.scene.borrow();
        let Some(recorder) = self
            .parent
            .as_ref()
            .filter(|parent| {
                scene.made.iter().any(|record| {
                    record.id == **parent && record.kind == NodeKind::ShortcutRecorder
                })
            })
            .and_then(|parent| scene.views.get(parent))
        else {
            return false;
        };
        if let Some(row) = scene
            .parents
            .get(self.parent.as_ref().expect("a menu has its recorder"))
            .and_then(|above| scene.slots.get(above))
            && let Some(stack) = row.stack(self.region)
            && let Some(at) = stack.arrangedSubviews().iter().position(|v| v == *recorder)
        {
            stack
                .insertArrangedSubview_atIndex(view, isize::try_from(at + 1).unwrap_or(isize::MAX));
        }
        true
    }

    /// The line that holds `last`, the control of a row the core stacks, and the unit after it:
    /// the control takes the slack of the line, as the core frames it, its parts at its start.
    pub(super) fn unit_line(&self, stack: &NSStackView, last: &NSView) -> Retained<NSStackView> {
        let own = last.downcast_ref::<NSStackView>();
        let line = stack::stack(
            MainThreadMarker::from(stack),
            stack::Axis::Horizontal,
            own.map_or_else(|| stack.spacing(), |own| own.spacing()),
        );
        let at = stack.arrangedSubviews().len() - 1;
        stack.removeArrangedSubview(last);
        last.removeFromSuperview();
        line.addArrangedSubview(last);
        stack.insertArrangedSubview_atIndex(&line, isize::try_from(at).unwrap_or(isize::MAX));
        if let Some(own) = own {
            own.setDistribution(NSStackViewDistribution::GravityAreas);
            own.setHuggingPriority_forOrientation(1.0, NSLayoutConstraintOrientation::Horizontal);
        } else {
            last.setContentHuggingPriority_forOrientation(
                1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        self.fit(&line, stack);
        line
    }

    /// The column of the radio above this node: made when its first line comes, in the place of
    /// the radio in its row, with the radio first. The column is then the outermost view of
    /// the radio.
    pub(super) fn radio_column(&self) -> Option<Retained<NSStackView>> {
        let parent = self.parent.as_ref()?;
        let mut scene = self.scene.borrow_mut();
        if let Some(Slot::Titled(column)) = scene.slots.get(parent) {
            return Some(column.clone());
        }
        let radio = scene.views.get(parent)?.clone();
        // SAFETY: `superview` only reads the view's parent, on the main thread.
        let row = unsafe { radio.superview() }?
            .downcast::<NSStackView>()
            .ok()?;
        let at = row.arrangedSubviews().iter().position(|v| v == radio)?;
        let spacing = row.customSpacingAfterView(&radio);
        let column = stack::stack(MainThreadMarker::from(&*row), stack::Axis::Vertical, 0.0);
        column.setAlignment(NSLayoutAttribute::Leading);
        row.insertArrangedSubview_atIndex(&column, isize::try_from(at).unwrap_or(isize::MAX));
        row.setCustomSpacing_afterView(spacing, &column);
        column.addArrangedSubview(&radio);
        // The radio stood as wide as its row when that stretches its children; moved out of
        // the row it loses that, so the column takes it.
        if scene
            .parents
            .get(parent)
            .is_some_and(|group| scene.fills.contains(group))
        {
            let insets = row.edgeInsets();
            let inside = -(insets.left + insets.right);
            let wide = column
                .widthAnchor()
                .constraintEqualToAnchor_constant(&row.widthAnchor(), inside);
            wide.setPriority(NSLayoutPriorityRequired - 1.0);
            widgets::activate(&[
                wide,
                column
                    .widthAnchor()
                    .constraintLessThanOrEqualToAnchor_constant(&row.widthAnchor(), inside),
            ]);
        }
        scene
            .views
            .insert(parent.clone(), Retained::into_super(column.clone()));
        scene
            .slots
            .insert(parent.clone(), Slot::Titled(column.clone()));
        Some(column)
    }
}
