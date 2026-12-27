// SPDX-License-Identifier: GPL-3.0-or-later
//! Host: the native container of a peer and how it adds, moves, removes and lays out its children.

use super::*;

mod layout;

/// The container of a node's children, in the order of the tree.
pub(super) struct Host {
    pub(super) slots: Slots,
    pub(super) entries: RefCell<Vec<Entry>>,
    /// The structure the children are laid out with now.
    pub(super) hint: Cell<Option<ContainerHint>>,
    /// The structure of the node in the wide form and in the compact one, as the core gives it.
    pub(super) forms: Cell<Option<[ContainerHint; 2]>>,
    /// What the owner of the container does in the compact form.
    pub(super) rule: Cell<Compact>,
    /// Whether the buttons of a line stand at its end (`LayoutSpec::buttons`).
    pub(super) buttons_end: Cell<bool>,
    /// The measure of the least height of a row, which the form in use pads.
    pub(super) row_least: Cell<Option<Measure>>,
    /// Whether the node has a title of its own, which its parts trail.
    pub(super) titled: Cell<bool>,
    pub(super) compact: Cell<bool>,
    /// Whether the core lays the node out in the compact form whatever the form of the page: it
    /// is in a table whose columns do not fit.
    pub(super) folded: Cell<bool>,
    /// The margin a board of cards keeps around them, which stands on both sides of the gap
    /// between two of them: the board's own, as the resolver counts it.
    pub(super) board_margin: Cell<u32>,
    /// The columns of a wrapping grid: their least width and their most, as the core declares them.
    pub(super) grid: Cell<Option<(Measure, u32)>>,
    /// The least width of one grid column, as the core measures the cards
    /// ([`tessera_ui::toolkit::layout::grid_track`]); 0 until the cards are measured.
    pub(super) track: Rc<Cell<u32>>,
    /// Whether the container is a segmented strip: every segment keeps one line, so the strip
    /// holds as many children per line as the core declares, never a provider guess.
    pub(super) segmented: Cell<bool>,
    /// The surface the children belong to, when the node is one.
    pub(super) surface: Option<Surface>,
    /// Inner `FlowWidget` created on demand when a `Slots::Flow` holds a `SizeRule::Fraction`
    /// child, so horizontal fractions are allocated proportionally without locking minimum width.
    pub(super) fraction_flow: RefCell<Option<FlowWidget>>,
    /// The table of the look: set by the factory that makes the container.
    pub(super) table: RefCell<LookTable>,
    /// Whether the flow that holds the children is the widget the parent holds: its top and start
    /// margins are the parent's `arrange` alone, so `lay_out` never writes them.
    pub(super) own_flow: Cell<bool>,
}

impl Host {
    pub(super) fn new(slots: Slots, surface: Option<Surface>) -> Rc<Self> {
        Rc::new(Self {
            slots,
            entries: RefCell::new(Vec::new()),
            hint: Cell::new(None),
            forms: Cell::new(None),
            rule: Cell::new(Compact::Keep),
            buttons_end: Cell::new(false),
            row_least: Cell::new(None),
            titled: Cell::new(false),
            compact: Cell::new(false),
            folded: Cell::new(false),
            board_margin: Cell::new(0),
            grid: Cell::new(None),
            track: Rc::new(Cell::new(0)),
            segmented: Cell::new(false),
            surface,
            fraction_flow: RefCell::new(None),
            table: RefCell::default(),
            own_flow: Cell::new(false),
        })
    }

    pub(super) fn orientation(&self) -> gtk4::Orientation {
        match self.hint.get().map(|hint| hint.axis) {
            Some(Axis::Horizontal) => gtk4::Orientation::Horizontal,
            _ => gtk4::Orientation::Vertical,
        }
    }

    pub(super) fn ensure_fraction_flow(&self, entries: &[Entry]) {
        let Slots::Flow(flow) = &self.slots else {
            return;
        };
        // Fractions, or columns that share the width equally (`1fr 1fr`), need the flow widget.
        let fills = entries
            .iter()
            .filter(|entry| matches!(entry.hint.size, SizeRule::Fill))
            .count();
        if self.fraction_flow.borrow().is_some()
            || !(fills > 1
                || entries
                    .iter()
                    .any(|entry| matches!(entry.hint.size, SizeRule::Fraction(..))))
        {
            return;
        }
        let group = FlowWidget::new(self.orientation());
        for entry in entries {
            if entry.slot == Some(Slot::Content)
                && let Some(placed) = &entry.placed
            {
                flow.remove(placed);
                group.append(placed);
                group.set_rule(&entry.widget, entry.hint.size);
            }
        }
        flow.append(&group);
        *self.fraction_flow.borrow_mut() = Some(group);
    }
    pub(super) fn table(&self) -> LookTable {
        self.table.borrow().clone()
    }

    /// Takes the table of the look the factory draws with.
    pub(super) fn set_table(&self, table: LookTable) {
        *self.table.borrow_mut() = table;
    }

    /// Marks the container as a segmented strip: from now on every addition keeps the line
    /// count to the children the strip holds, so all of the core's segments fit one line.
    pub(super) fn set_segmented(&self) {
        self.segmented.set(true);
    }

    /// Adds the child `node` at its index; `placed` says whether it takes a place in the flow.
    pub(super) fn add(&self, node: &ResolvedNode, widget: &gtk4::Widget, placed: bool) {
        let hint = self.child_hint(node);
        // A unit stays on the line of its number (`ChildHint::keeps_with_previous`): it joins
        // the box of the control before it, so a narrow row never wraps it away.
        if hint.keeps_with_previous
            && matches!(self.slots, Slots::Row { .. })
            && let Some(previous) = node.index.checked_sub(1).and_then(|at| {
                self.entries
                    .borrow()
                    .get(at)
                    .map(|entry| entry.widget.clone())
            })
            && let Some(line) = previous.downcast_ref::<gtk4::Box>()
        {
            widget.set_valign(gtk4::Align::Center);
            line.append(widget);
            return;
        }
        mark_inline_run(widget, hint.inline_run);
        mark_keep_with_previous(widget, hint.keeps_with_previous);
        inline_flow::mark_can_break_before(widget, hint.can_break_before);
        let slot = placed.then(|| {
            self.slots
                .slot_for(hint.region, node.kind, hint.before_title)
        });
        let entry = Entry {
            id: node.id.clone(),
            kind: node.kind,
            slot,
            widget: widget.clone(),
            placed: None,
            hint,
            own_line: child_form(&node.layout, true).own_line,
            indent: Self::indent_name(node, &hint),
        };
        self.insert(entry, node.index);
    }

    /// Inserts `entry` so that it has `index` earlier siblings, of any slot.
    pub(super) fn insert(&self, mut entry: Entry, index: usize) {
        let mut entries = self.entries.borrow_mut();
        let at = index.min(entries.len());
        if matches!(entry.hint.size, SizeRule::Fraction(..)) {
            self.ensure_fraction_flow(&entries);
        }
        if let Some(slot) = entry.slot {
            let mut before = entries[..at]
                .iter()
                .filter(|other| other.slot == Some(slot));
            let position = before.clone().count();
            let after = before.next_back().and_then(|other| other.placed.clone());
            let placed = if slot == Slot::Content
                && let Some(group) = self.fraction_flow.borrow().as_ref()
            {
                group.insert_child_after(&entry.widget, after.as_ref());
                text_sink::watch_stops(&entry.widget);
                entry.widget.clone()
            } else {
                self.slots.put(
                    slot,
                    &entry.widget,
                    after.as_ref(),
                    position,
                    self.grid.get().is_some(),
                )
            };
            entry.placed = Some(placed);
        }
        entries.insert(at, entry);
        self.slots.sync_text_stops(&entries);
        if self.segmented.get()
            && let Slots::Wrap(strip) = &self.slots
        {
            // One line for every segment the core declares: the count the strip holds now,
            // never a provider guess.
            let count = strip.observe_children().n_items().max(1);
            strip.set_max_children_per_line(count);
        }
        self.show_for(&entries[at]);
        // A new first child demotes the old one, so every margin is set again.
        for index in 0..entries.len() {
            self.arrange(&entries, index);
        }
        if matches!(self.slots, Slots::Row { .. })
            && matches!(entries[at].hint.size, SizeRule::Fill)
        {
            drop(entries);
            self.lay_out();
        }
    }

    /// Takes the child out of the flow, still counted among the siblings.
    pub(super) fn take_entry(&self, id: &NodeId) -> Option<Entry> {
        let mut entries = self.entries.borrow_mut();
        let at = entries.iter().position(|entry| &entry.id == id)?;
        let mut entry = entries.remove(at);
        if let (Some(slot), Some(placed)) = (entry.slot, entry.placed.take()) {
            if slot == Slot::Content
                && let Some(group) = self.fraction_flow.borrow().as_ref()
            {
                group.remove(&placed);
                text_sink::mind_stops(group.upcast_ref());
            } else {
                self.slots.take(slot, &placed);
            }
        }
        self.slots.sync_text_stops(&entries);
        Some(entry)
    }

    /// Puts the child at `index` among its siblings, as the earlier patches left them.
    pub(super) fn relocate(&self, id: &NodeId, index: usize) {
        if let Some(entry) = self.take_entry(id) {
            self.insert(entry, index);
        }
    }

    /// Puts `widget` where the child `id` sits in the rows of this list, in its place among
    /// the siblings. `false` where the container is not a list of rows.
    pub(super) fn replace(&self, id: &NodeId, widget: &gtk4::Widget) -> bool {
        if !matches!(self.slots, Slots::Rows(_)) {
            return false;
        }
        let Some(at) = self
            .entries
            .borrow()
            .iter()
            .position(|entry| &entry.id == id)
        else {
            return false;
        };
        let Some(mut entry) = self.take_entry(id) else {
            return false;
        };
        mark_inline_run(widget, entry.hint.inline_run);
        mark_keep_with_previous(widget, entry.hint.keeps_with_previous);
        inline_flow::mark_can_break_before(widget, entry.hint.can_break_before);
        entry.widget = widget.clone();
        self.insert(entry, at);
        true
    }

    pub(super) fn remove(&self, id: &NodeId) {
        self.take_entry(id);
    }

    /// How the core places the child `node` among its siblings in the wide form, with the
    /// values of the table of the look.
    fn child_hint(&self, node: &ResolvedNode) -> ChildHint {
        let declared = TreeNode::new(node.id.clone(), node.kind)
            .with_look(node.look)
            .with_layout(node.layout);
        child_hints(&declared, false, &self.table(), &node.drawn)
    }

    /// The name of the space a group indented in the compact form stands in by: the pad the
    /// container hint declares, for a child whose hint says it indents.
    fn indent_name(node: &ResolvedNode, hint: &ChildHint) -> Option<Spacing> {
        (hint.compact == Compact::Indent)
            .then(|| container_form(&node.layout, node.look, true, &node.drawn).pad_name)
            .flatten()
    }

    /// The layout of the child `node` changed: its alignment and size follow.
    pub(super) fn restyle(&self, node: &ResolvedNode) {
        let hint = self.child_hint(node);
        let mut entries = self.entries.borrow_mut();
        if let Some(at) = entries.iter().position(|entry| entry.id == node.id) {
            entries[at].hint = hint;
            mark_inline_run(&entries[at].widget, hint.inline_run);
            mark_keep_with_previous(&entries[at].widget, hint.keeps_with_previous);
            inline_flow::mark_give_way(&entries[at].widget, hint.give_way);
            inline_flow::mark_can_break_before(&entries[at].widget, hint.can_break_before);
            entries[at].own_line = child_form(&node.layout, true).own_line;
            entries[at].indent = Self::indent_name(node, &entries[at].hint);
            self.ensure_fraction_flow(&entries);
            self.arrange(&entries, at);
        }
    }
}

/// Marks `widget` as an inline run of the text before it when its hint declares one
/// ([`ChildHint::inline_run`]), so the wrapping layout runs it on in that text's last line.
fn mark_inline_run(widget: &gtk4::Widget, inline_run: bool) {
    if inline_run {
        widget.add_css_class(inline_flow::INLINE_RUN);
    } else {
        widget.remove_css_class(inline_flow::INLINE_RUN);
    }
}

fn mark_keep_with_previous(widget: &gtk4::Widget, keep: bool) {
    if keep {
        widget.add_css_class(inline_flow::KEEP_WITH_PREVIOUS);
    } else {
        widget.remove_css_class(inline_flow::KEEP_WITH_PREVIOUS);
    }
}

pub(super) fn align_across(
    widget: &gtk4::Widget,
    axis: Axis,
    align: Align,
    kind: NodeKind,
    span: Span,
) {
    let across = match (span, align) {
        (Span::Full, _) => gtk4::Align::Fill,
        (Span::Content, Align::Stretch) => {
            if !stretches_across(align, axis, kind, span)
                || (axis == Axis::Vertical
                    && (widget.has_css_class("tessera-plain-button")
                        || widget.has_css_class(AREA_SEGMENT_STYLE.trim_start_matches('.'))
                        || widget.is::<gtk4::Switch>()))
            {
                gtk4::Align::Start
            } else if axis == Axis::Vertical
                && widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.max_width_chars() > 0)
            {
                // A text that names where it wraps is as wide as those characters, not as the page.
                gtk4::Align::Start
            } else {
                gtk4::Align::Fill
            }
        }
        (Span::Content, Align::Start) => gtk4::Align::Start,
        (Span::Content, Align::Center) => gtk4::Align::Center,
        (Span::Content, Align::End) => gtk4::Align::End,
    };
    match axis {
        Axis::Horizontal => widget.set_valign(across),
        Axis::Vertical => widget.set_halign(across),
    }
}

/// shortcut: `AtMost` leaves the widget alone, because GTK has no maximum size on a child;
/// upgrade when a node needs an exact cap. `Fraction` is allocated proportionally by
/// `FlowWidget` when horizontal, so it does not set `hexpand`/`vexpand` here.
/// `Metric` is the minimum GTK knows, and the widget does not expand: it is the exact extent
/// where the widget's natural size does not exceed it, and the widget must not grow with its
/// content (the sidebar keeps its natural size down in its own constructor).
pub(super) fn size_along(
    widget: &gtk4::Widget,
    axis: Axis,
    region: Region,
    rule: SizeRule,
    table: &impl TranslationTable,
) {
    let rule = if region == Region::Content {
        rule.along(axis)
    } else {
        rule
    };
    let least = match rule {
        SizeRule::Metric(Measure::SidebarWidth) => {
            px(text_scaled(table.metric(Measure::SidebarWidth)))
        }
        SizeRule::AtLeast(measure) | SizeRule::Metric(measure) => px(table.metric(measure)),
        SizeRule::Control(size) => px(table.control_size(size)),
        SizeRule::Intrinsic | SizeRule::AtMost(_) | SizeRule::Fill | SizeRule::Fraction(..) => {
            UNSET_SIZE
        }
    };
    let fills = matches!(rule, SizeRule::Fill);
    let (width, height) = widget.size_request();
    match axis {
        Axis::Horizontal => {
            let width = if least != UNSET_SIZE { least } else { width };
            widget.set_size_request(width, height);
            widget.set_hexpand(fills || widget.hexpands());
        }
        Axis::Vertical => {
            let height = if least != UNSET_SIZE { least } else { height };
            widget.set_size_request(width, height);
            widget.set_vexpand(fills || widget.vexpands());
        }
    }
}
