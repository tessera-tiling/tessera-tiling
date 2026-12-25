// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a container puts its children: the slots of a shell, the entries they hold and the surface a peer lives on.

use super::*;

/// The place of a node among the children of its container.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Slot {
    Content,
    /// Before the title of a row, at the start of its line.
    BeforeTitle,
    Header,
    Middle,
    Overlay,
    /// Under the line of a row: the refusal of its control.
    Below,
    /// Under the title of a row: its description or note.
    UnderTitle,
    /// The line of buttons at the foot of a question.
    Footer,
}

/// The line itself or the label inside the box that caps its wrap width.
fn text_label(widget: &gtk4::Widget) -> Option<gtk4::Label> {
    if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
        return Some(label.clone());
    }
    widget
        .layout_manager()?
        .downcast::<crate::preferences::pictures::picture::ColumnLayout>()
        .ok()?;
    widget.first_child().and_downcast::<gtk4::Label>()
}

/// The parts of a window: the header bar, the middle band that holds the sidebar and the page,
/// and a layer over all of them.
pub(super) struct Shell {
    pub(super) window: gtk4::Window,
    pub(super) overlay: gtk4::Overlay,
    pub(super) middle: gtk4::Box,
}

impl Shell {
    pub(super) fn put(&self, slot: Slot, widget: &gtk4::Widget, after: Option<&gtk4::Widget>) {
        match slot {
            Slot::Header => self.window.set_titlebar(Some(widget)),
            Slot::Overlay => self.overlay.add_overlay(widget),
            Slot::Middle
            | Slot::Content
            | Slot::BeforeTitle
            | Slot::Below
            | Slot::UnderTitle
            | Slot::Footer => {
                insert_in(&self.middle, widget, after);
            }
        }
    }

    pub(super) fn take(&self, slot: Slot, widget: &gtk4::Widget) {
        match slot {
            Slot::Header => self.window.set_titlebar(None::<&gtk4::Widget>),
            Slot::Overlay => self.overlay.remove_overlay(widget),
            Slot::Middle
            | Slot::Content
            | Slot::BeforeTitle
            | Slot::Below
            | Slot::UnderTitle
            | Slot::Footer => self.middle.remove(widget),
        }
    }

    /// The compact form stacks the sidebar's place and the page along the vertical axis.
    pub(super) fn set_compact(&self, compact: bool) {
        self.middle.set_orientation(if compact {
            gtk4::Orientation::Vertical
        } else {
            gtk4::Orientation::Horizontal
        });
        if compact {
            self.window.add_css_class(COMPACT_CLASS);
        } else {
            self.window.remove_css_class(COMPACT_CLASS);
        }
    }
}

/// The native container the children of a node go in.
pub(super) enum Slots {
    /// A `GtkBox`: the container of the structure that GTK lays out itself.
    Flow(gtk4::Box),
    /// The body of a question (`flow`) over the line of its buttons (`buttons`), which sits at
    /// the end: the order of the children is the order the node declares.
    Alert {
        flow: gtk4::Box,
        buttons: gtk4::Box,
    },
    /// A row of a list: the line holding what sits before the title (`line`), the title and its
    /// controls (`flow`). What the row reports about its control goes `below` the line.
    Row {
        line: gtk4::Box,
        flow: gtk4::Box,
        below: gtk4::Box,
        under: gtk4::Box,
    },
    /// A `GtkListBox`: every child sits in its own row, unless it is a `GtkListBoxRow` already
    /// (a row the look drew itself), which the list holds as it is.
    Rows(gtk4::ListBox),
    /// A `GtkFlowBox` that wraps its children onto lines: every child sits in its own item.
    Wrap(gtk4::FlowBox),
    /// A widget the children are parented to (a popover over its entry).
    Anchor(gtk4::Widget),
    Shell(Shell),
}

impl Slots {
    /// The `GtkBox` that lays the children out, for the slots that have one.
    pub(super) fn flow(&self) -> Option<&gtk4::Box> {
        match self {
            Self::Flow(flow) | Self::Row { flow, .. } | Self::Alert { flow, .. } => Some(flow),
            Self::Rows(_) | Self::Wrap(_) | Self::Anchor(_) | Self::Shell(_) => None,
        }
    }

    /// Appends content the tree does not describe; `false` where the container takes none.
    pub(super) fn mount(&self, widget: &gtk4::Widget) -> bool {
        match self {
            Self::Flow(flow) | Self::Row { flow, .. } | Self::Alert { flow, .. } => {
                flow.append(widget)
            }
            Self::Rows(_) | Self::Wrap(_) | Self::Anchor(_) | Self::Shell(_) => return false,
        }
        true
    }

    pub(super) fn slot_for(&self, region: Region, kind: NodeKind, before_title: bool) -> Slot {
        match (self, region) {
            (Self::Alert { .. }, _) if kind == NodeKind::Button => Slot::Footer,
            (Self::Row { .. }, _) if kind == NodeKind::Feedback => Slot::Below,
            (Self::Row { .. }, _) if kind == NodeKind::Note => Slot::UnderTitle,
            (Self::Row { .. }, _) if before_title => Slot::BeforeTitle,
            (Self::Shell(_), Region::Header) => Slot::Header,
            (Self::Shell(_), Region::Sidebar | Region::Content) => Slot::Middle,
            (Self::Shell(_), Region::Overlay) => Slot::Overlay,
            // An `Overlay` region floats over the whole window wherever the tree parents it.
            (_, Region::Overlay) => Slot::Overlay,
            _ => Slot::Content,
        }
    }

    /// The window's overlay layer, where `Region::Overlay` children float over everything: the
    /// shell's own, or the one this container already sits inside.
    pub(super) fn window_overlay(&self) -> Option<gtk4::Overlay> {
        let widget: &gtk4::Widget = match self {
            Self::Shell(shell) => return Some(shell.overlay.clone()),
            Self::Flow(flow) => flow.upcast_ref(),
            Self::Alert { flow, .. } | Self::Row { flow, .. } => flow.upcast_ref(),
            Self::Rows(list) => list.upcast_ref::<gtk4::Widget>(),
            Self::Wrap(flow_box) => flow_box.upcast_ref::<gtk4::Widget>(),
            Self::Anchor(widget) => widget,
        };
        widget
            .ancestor(gtk4::Overlay::static_type())
            .and_downcast::<gtk4::Overlay>()
    }

    /// Puts `widget` in `slot` after its previous sibling `after` (or at `position` among the
    /// rows) and answers what now sits in the container: the widget, or its row.
    pub(super) fn put(
        &self,
        slot: Slot,
        widget: &gtk4::Widget,
        after: Option<&gtk4::Widget>,
        position: usize,
        is_grid: bool,
    ) -> gtk4::Widget {
        let placed = self.place(slot, widget, after, position, is_grid);
        super::text_sink::watch_stops(&placed);
        placed
    }

    fn place(
        &self,
        slot: Slot,
        widget: &gtk4::Widget,
        after: Option<&gtk4::Widget>,
        position: usize,
        is_grid: bool,
    ) -> gtk4::Widget {
        if slot == Slot::Overlay
            && let Some(overlay) = self.window_overlay()
        {
            overlay.add_overlay(widget);
            return widget.clone();
        }
        match self {
            Self::Flow(flow) => {
                insert_in(flow, widget, after);
                widget.clone()
            }
            Self::Alert { flow, buttons } => {
                let target = if slot == Slot::Footer { buttons } else { flow };
                insert_in(target, widget, after);
                widget.clone()
            }
            Self::Row {
                line,
                flow,
                below,
                under,
            } => {
                let target = match slot {
                    Slot::BeforeTitle => line,
                    Slot::Below => below,
                    Slot::UnderTitle => under,
                    _ => flow,
                };
                insert_in(target, widget, after);
                widget.clone()
            }
            Self::Rows(list) if widget.is::<gtk4::ListBoxRow>() => {
                list.insert(widget, i32::try_from(position).unwrap_or(-1));
                widget.clone()
            }
            Self::Rows(list) => {
                let row = gtk4::ListBoxRow::builder()
                    .activatable(false)
                    .selectable(false)
                    .focusable(holds_list(widget))
                    .child(widget)
                    .css_classes(if widget.has_css_class("tessera-flush") {
                        vec![ROW_CLASS, FLUSH_ROW_CLASS]
                    } else {
                        vec![ROW_CLASS]
                    })
                    .build();
                // A row with nothing to show is no row, for the eye and for Tab.
                widget
                    .bind_property("visible", &row, "visible")
                    .sync_create()
                    .build();
                if let Some(label) = text_label(widget) {
                    row.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                        label.upcast_ref()
                    ])]);
                }
                list.insert(&row, i32::try_from(position).unwrap_or(-1));
                row.upcast()
            }
            Self::Wrap(wrap) => {
                // A FlowBox answers Tab itself: when Tab reaches a child with nothing to
                // focus, the box keeps the focus there and Tab never leaves it. `mind_stops`
                // decides whether the child is that stop.
                let item = gtk4::FlowBoxChild::builder()
                    .focusable(false)
                    .child(widget)
                    .css_classes(["tessera-flow-child"])
                    .build();
                // Only the area board suppresses natural widths. A grid needs them so GTK
                // can wrap at allocation time, even before the frame clock updates its cap.
                if !is_grid && wrap.has_css_class(factory::BOARD_CLASS) {
                    least_width::LeastWidth::apply(&item);
                }
                widget
                    .bind_property("visible", &item, "visible")
                    .sync_create()
                    .build();
                wrap.insert(&item, i32::try_from(position).unwrap_or(-1));
                item.upcast()
            }
            Self::Anchor(anchor) => {
                widget.set_parent(anchor);
                // A parented popover must leave before its owner is finalised.
                let popover = widget.clone();
                anchor.connect_destroy(move |_| popover.unparent());
                widget.clone()
            }
            Self::Shell(shell) => {
                shell.put(slot, widget, after);
                widget.clone()
            }
        }
    }

    pub(super) fn take(&self, slot: Slot, placed: &gtk4::Widget) {
        let holder = placed.parent();
        self.unplace(slot, placed);
        if let Some(holder) = holder {
            super::text_sink::mind_stops(&holder);
        }
    }

    fn unplace(&self, slot: Slot, placed: &gtk4::Widget) {
        if slot == Slot::Overlay
            && let Some(overlay) = self.window_overlay()
        {
            overlay.remove_overlay(placed);
            return;
        }
        match self {
            Self::Flow(flow) => flow.remove(placed),
            Self::Alert { flow, buttons } => {
                if slot == Slot::Footer {
                    buttons.remove(placed);
                } else {
                    flow.remove(placed);
                }
            }
            Self::Row {
                line,
                flow,
                below,
                under,
            } => {
                let target = match slot {
                    Slot::BeforeTitle => line,
                    Slot::Below => below,
                    Slot::UnderTitle => under,
                    _ => flow,
                };
                target.remove(placed);
            }
            Self::Rows(list) => list.remove(placed),
            Self::Wrap(wrap) => wrap.remove(placed),
            Self::Anchor(_) => placed.unparent(),
            Self::Shell(shell) => shell.take(slot, placed),
        }
    }

    /// GTK tries only the next sensitive row. In a mixed list a text row must
    /// carry Tab onwards to the controls beyond it. A list of labels can be
    /// skipped as a whole, leaving the labels available to reader navigation.
    pub(super) fn sync_text_stops(&self, entries: &[Entry]) {
        if !matches!(self, Self::Rows(_)) {
            return;
        }
        let rows = entries
            .iter()
            .filter(|entry| entry.slot == Some(Slot::Content));
        let mixed = rows
            .clone()
            .any(|entry| text_label(&entry.widget).is_none());
        for entry in rows {
            if text_label(&entry.widget).is_some()
                && let Some(row) = &entry.placed
            {
                row.set_focusable(mixed);
            }
        }
    }

    /// The axis children run along in `slot`.
    pub(super) fn axis(&self, slot: Slot, hint: ContainerHint) -> Axis {
        match (self, slot) {
            (Self::Shell(_), Slot::Middle) => Axis::Horizontal,
            (Self::Shell(_), _) => Axis::Vertical,
            (Self::Alert { .. }, Slot::Footer) => Axis::Horizontal,
            _ => hint.axis,
        }
    }
}

/// One child of a [`Host`].
pub(super) struct Entry {
    pub(super) id: NodeId,
    pub(super) kind: NodeKind,
    /// `None` for a child that keeps no place in the flow (a window of its own).
    pub(super) slot: Option<Slot>,
    pub(super) widget: gtk4::Widget,
    /// What the container holds for `widget`: the widget, or its row.
    pub(super) placed: Option<gtk4::Widget>,
    /// How the core places the child among its siblings in the wide form.
    pub(super) hint: ChildHint,
    /// The child takes a line of its own in the compact form ([`ChildHint::own_line`]).
    pub(super) own_line: bool,
    /// The space a group indented in the compact form stands in by ([`Compact::Indent`]).
    pub(super) indent: Option<Spacing>,
}

/// How a surface is shown; its parts answer for it when the tree asks.
#[derive(Clone)]
pub(super) enum Surface {
    /// A window of its own.
    Window(gtk4::Window),
    /// A layer inside the window that holds it.
    Layer(gtk4::Widget),
}

impl Surface {
    pub(super) fn present(&self) {
        match self {
            Self::Window(window) => window.present(),
            Self::Layer(layer) => layer.set_visible(true),
        }
    }

    pub(super) fn close(&self) {
        match self {
            Self::Window(window) => window.set_visible(false),
            Self::Layer(layer) => layer.set_visible(false),
        }
    }

    pub(super) fn is_open(&self) -> bool {
        match self {
            Self::Window(window) => window.is_visible(),
            Self::Layer(layer) => layer.is_visible(),
        }
    }
}
