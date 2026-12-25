// SPDX-License-Identifier: GPL-3.0-or-later
//! Places a peer among its siblings in the parent's slot.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, Message};
use objc2_app_kit::{
    NSBox, NSImageView, NSLayoutAttribute, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultHigh, NSLayoutPriorityDefaultLow, NSLayoutPriorityRequired, NSStackView,
    NSStackViewDistribution, NSStackViewGravity, NSUserInterfaceLayoutOrientation, NSView,
};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::layout::{Align, Axis, Region, TranslationTable, describes_row};

use super::containers::share_caption_width;
use super::native::{Float, Native, Slot};
use super::peer::AppKitPeer;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
use tessera_ui::toolkit::names::Spacing;

mod fit;
mod slots;

impl AppKitPeer {
    /// The axis of the container of this node: the flow of a board puts its cards side by side.
    pub(super) fn parent_axis(&self) -> Axis {
        let Some(slot) = self.parent_slot() else {
            return Axis::Vertical;
        };
        let axis = |stack: &NSStackView| {
            if stack.orientation() == NSUserInterfaceLayoutOrientation::Horizontal {
                Axis::Horizontal
            } else {
                Axis::Vertical
            }
        };
        match slot {
            Slot::Board(_) | Slot::Wrapped { .. } => Axis::Horizontal,
            Slot::Stack(stack) | Slot::Titled(stack) | Slot::Headed(stack) => axis(&stack),
            Slot::Split {
                sidebar,
                detail,
                header,
            } => axis(match self.region {
                Region::Sidebar => &sidebar,
                Region::Header => &header,
                _ => &detail,
            }),
            Slot::Rows { .. } => Axis::Vertical,
            Slot::Scrolled { rows, .. } => axis(&rows),
        }
    }

    /// Puts the native object at `index` among the children of its parent.
    pub(super) fn place(&self, index: usize) {
        // A radio takes the height of the line its own role names: the band the core measures
        // it with (`layout::title_band`), so the line under it stands where the core says.
        self.set_band();
        // A toast over the pane of the window takes no place in the flow of its page.
        let floating = self.scene.borrow().floating.get(&self.id).copied();
        if let (Some(float), Some(view)) = (floating, self.native.outer()) {
            if let Some(host) = self.scene.borrow().host.clone() {
                float_in(view, &host, float);
            }
            return;
        }
        if self.scene.borrow().chip_notes.contains_key(&self.id) {
            self.place_under_chip();
            return;
        }
        // The badge of a card stands in the panel over the card, which places it.
        if self.kind == NodeKind::Diagram && self.region == Region::Overlay {
            self.scene.borrow_mut().badged.extend(self.parent.clone());
            return;
        }
        let badged = self
            .parent
            .as_ref()
            .is_some_and(|parent| self.scene.borrow().badged.contains(parent));
        let index = index.saturating_sub(usize::from(badged));
        match (&self.native, self.parent_slot()) {
            (
                Native::Row {
                    cell,
                    source,
                    table,
                },
                _,
            ) => {
                source.insert(cell, index);
                table.reloadData();
                source.select(table);
            }
            (native, Some(Slot::Board(board))) | (native, Some(Slot::Wrapped { board })) => {
                let hosted = self.host_view();
                if let Some(view) = hosted.as_deref().or_else(|| native.outer()) {
                    // The board keeps around each card the margin the core declares for it.
                    board.set_margin(f64::from(self.margin));
                    board.put(view, index);
                    self.space_under_title(&board, view);
                }
            }
            // An overlay stands over the detail column at its foot and takes no room in the stack,
            // as the resolver counts it: the page keeps the whole column.
            (native, Some(Slot::Split { detail, .. })) if self.region == Region::Overlay => {
                // SAFETY: `superview` only reads the view's parent, on the main thread.
                let column = unsafe { detail.superview() };
                if let (Some(view), Some(column)) = (native.outer(), column) {
                    column.addSubview(view);
                    view.setTranslatesAutoresizingMaskIntoConstraints(false);
                    widgets::activate(&[
                        view.leadingAnchor()
                            .constraintEqualToAnchor(&column.leadingAnchor()),
                        view.trailingAnchor()
                            .constraintEqualToAnchor(&column.trailingAnchor()),
                        view.bottomAnchor()
                            .constraintEqualToAnchor(&column.bottomAnchor()),
                    ]);
                }
            }
            // The description of a titled row on one line stands under the title, one column
            // with it that takes the room the trailing parts leave (the core's rule).
            (native, Some(Slot::Titled(stack)))
                if stack.orientation() == NSUserInterfaceLayoutOrientation::Horizontal
                    && self
                        .parent
                        .as_ref()
                        .is_some_and(|row| describes_row(row, &self.id, self.kind)) =>
            {
                if !self.place_description(&stack, native) {
                    return;
                }
            }
            // A button of a dialog that puts its buttons beside its title ends that line.
            (native, Some(Slot::Titled(stack)))
                if self.kind == NodeKind::Button
                    && self
                        .parent
                        .as_ref()
                        .is_some_and(|parent| self.scene.borrow().title_lines.contains(parent)) =>
            {
                let line = stack
                    .arrangedSubviews()
                    .firstObject()
                    .and_then(|view| view.downcast::<NSStackView>().ok());
                if let (Some(view), Some(line)) = (native.outer(), line) {
                    line.addView_inGravity(view, NSStackViewGravity::Trailing);
                }
            }
            (native, Some(Slot::Titled(stack)))
                if self.kind == NodeKind::Button
                    && self.parent.as_ref().is_some_and(|parent| {
                        self.scene.borrow().button_ends.contains_key(parent)
                    }) =>
            {
                self.place_in_button_line(&stack, native);
            }
            // A button of a line that puts its buttons at one end of it stands in that end.
            (native, Some(Slot::Stack(stack)))
                if self.kind == NodeKind::Button
                    && self.parent.as_ref().is_some_and(|parent| {
                        self.scene.borrow().button_ends.contains_key(parent)
                    }) =>
            {
                let end = self
                    .parent
                    .as_ref()
                    .and_then(|parent| self.scene.borrow().button_ends.get(parent).copied());
                if let (Some(view), Some(end)) = (native.outer(), end) {
                    stack.addView_inGravity(
                        view,
                        match end {
                            Align::Start | Align::Stretch => NSStackViewGravity::Leading,
                            Align::Center => NSStackViewGravity::Center,
                            Align::End => NSStackViewGravity::Trailing,
                        },
                    );
                    self.fit(view, &stack);
                }
            }
            (native, Some(slot)) => {
                if !self.place_in_slot(native, &slot, index) {
                    return;
                }
            }
            // The line a radio holds under its title: the radio and its lines are one column,
            // the radio first, as the core's frame of the radio takes them.
            (native, None) if self.holds_radio_lines() => {
                let (Some(view), Some(column)) = (native.outer(), self.radio_column()) else {
                    return;
                };
                stack::add_wide(&column, view);
                self.space_before();
            }
            // The menu of a recorder stands in the row of the recorder, right after it.
            (native, None) => {
                if !self.place_after_recorder(native) {
                    return;
                }
            }
        }
        // A radio joins its group wherever it stands: in a stack or on a board.
        if self.kind == NodeKind::Radio {
            self.join_radio_group();
        }
    }

    /// The note a chip describes stands in that chip's column, under the chip.
    fn place_under_chip(&self) {
        let Some(view) = self.native.outer() else {
            return;
        };
        let Some(chip) = self.scene.borrow().chip_notes.get(&self.id).cloned() else {
            return;
        };
        let Some(column) = self.scene.borrow().chip_columns.get(&chip).cloned() else {
            return;
        };
        // SAFETY: `superview` only reads the parent, on the main thread.
        let placed = unsafe { view.superview() }.is_some_and(|parent| &*parent == column.as_ref());
        if !placed {
            column.addArrangedSubview(view);
        }
    }

    /// The view the parent arranges: a described chip stands as its column.
    pub(super) fn host_view(&self) -> Option<Retained<NSView>> {
        if let Some(column) = self.scene.borrow().chip_columns.get(&self.id) {
            return Some(Retained::into_super(column.clone()));
        }
        self.native.outer().map(|view| view.retain())
    }

    /// The first card of a titled group stands the gap of its lead under the title (a flush one
    /// the heading gap), past the margin the board keeps around it (`layout::space_before`).
    fn space_under_title(&self, board: &NSView, card: &NSView) {
        let space = if self.flush {
            Some(Spacing::Heading)
        } else {
            self.lead.get()
        };
        let group = self
            .parent
            .as_ref()
            .and_then(|parent| self.scene.borrow().views.get(parent).cloned())
            .and_then(|view| view.downcast::<NSStackView>().ok());
        if let (Some(space), Some(group)) = (space, group)
            && board.subviews().iter().position(|view| &*view == card) == Some(0)
            && let Some(title) = group.arrangedSubviews().firstObject()
            && &*title != board
        {
            group.setCustomSpacing_afterView(f64::from(self.table.spacing(space)), &title);
        }
    }

    /// The inset the line of a note starts in by, as the core declares it on the note.
    pub(super) fn note_inset(&self) -> Option<tessera_ui::toolkit::names::Measure> {
        if self.kind != NodeKind::Note {
            return None;
        }
        self.scene.borrow().note_insets.get(&self.id).copied()
    }

    /// Whether the node above this one is a radio: it holds the line under its title.
    fn holds_radio_lines(&self) -> bool {
        let scene = self.scene.borrow();
        self.parent.as_ref().is_some_and(|parent| {
            scene
                .made
                .iter()
                .any(|record| record.id == *parent && record.kind == NodeKind::Radio)
        })
    }

    /// The band of a radio: the height of the line its own role names, as the core measures
    /// it (`layout::title_band`). The radio takes it, so the line under it stands where the
    /// core says.
    pub(super) fn set_band(&self) {
        if self.kind != NodeKind::Radio {
            return;
        }
        let Some(view) = self.native.outer() else {
            return;
        };
        let height = self.table.text(self.line_role());
        let mut band = self.band.borrow_mut();
        match band.as_ref() {
            Some(constraint) => constraint.setConstant(height),
            None => {
                let constraint = view
                    .heightAnchor()
                    .constraintGreaterThanOrEqualToConstant(height);
                constraint.setActive(true);
                *band = Some(constraint);
            }
        }
    }
}

/// Floats `view` over the window that holds `pane`, as the anchor of its node says: centred
/// across the whole window (its content view, which spans the sidebar) and the distance above
/// its bottom edge that the anchor declares, or centred over it in both directions. While no
/// window holds `pane`, `pane` is the host. A view already there stays.
pub(crate) fn float_in(view: &NSView, pane: &NSView, float: Float) {
    let host = pane
        .window()
        .and_then(|window| window.contentView())
        .unwrap_or_else(|| pane.retain());
    let host = &*host;
    // SAFETY: `superview` only reads the view's parent, on the main thread.
    if unsafe { view.superview() }.is_some_and(|above| std::ptr::eq(&*above, host)) {
        return;
    }
    host.addSubview(view);
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    let mut pinned = vec![
        view.centerXAnchor()
            .constraintEqualToAnchor(&host.centerXAnchor()),
    ];
    match float {
        Float::Center { cap } => {
            pinned.push(
                view.centerYAnchor()
                    .constraintEqualToAnchor(&host.centerYAnchor()),
            );
            if let Some(cap) = cap {
                pinned.push(view.widthAnchor().constraintLessThanOrEqualToConstant(cap));
            }
        }
        Float::TopCenter { cap } => {
            pinned.push(view.topAnchor().constraintEqualToAnchor(&host.topAnchor()));
            if let Some(cap) = cap {
                pinned.push(view.widthAnchor().constraintLessThanOrEqualToConstant(cap));
            }
        }
        Float::BottomCenter { gap, cap } => {
            pinned.push(
                view.bottomAnchor()
                    .constraintEqualToAnchor_constant(&host.bottomAnchor(), -gap),
            );
            // The float keeps the distance it declares from the sides too: a narrow window
            // makes its text wrap and never run past the window.
            pinned.push(
                view.leadingAnchor()
                    .constraintGreaterThanOrEqualToAnchor_constant(&host.leadingAnchor(), gap),
            );
            pinned.push(
                view.trailingAnchor()
                    .constraintLessThanOrEqualToAnchor_constant(&host.trailingAnchor(), -gap),
            );
            if let Some(cap) = cap {
                pinned.push(view.widthAnchor().constraintLessThanOrEqualToConstant(cap));
            }
        }
    }
    widgets::activate(&pinned);
}

/// Whether `line` is the stack of a box and its arrows alone: a horizontal stack of controls, no
/// knob and no line of its own inside it.
fn is_bare_box(line: &NSStackView) -> bool {
    line.orientation() == NSUserInterfaceLayoutOrientation::Horizontal
        && line.arrangedSubviews().iter().all(|part| {
            part.downcast_ref::<objc2_app_kit::NSSlider>().is_none()
                && part.downcast_ref::<NSStackView>().is_none()
        })
}

/// Whether `line` is the own stack of a number with a knob: the knob is one of its parts.
fn holds_knob(line: &NSStackView) -> bool {
    line.arrangedSubviews()
        .iter()
        .any(|part| part.downcast_ref::<objc2_app_kit::NSSlider>().is_some())
}

#[cfg(test)]
mod tests;
