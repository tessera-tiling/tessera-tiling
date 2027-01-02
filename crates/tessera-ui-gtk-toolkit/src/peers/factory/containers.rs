// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the containers: the window, its header, footer and sidebar, navigation, search, pages, groups, folds, cards, lists and list rows.

use super::*;
use tessera_ui::toolkit::layout::Inset;

impl GtkFactory {
    pub(super) fn realize_window(&mut self, node: &ResolvedNode) -> GtkWindow {
        let (built, window) = window_of(&self.app);
        let core = self.core(node, built);
        finished(GtkWindow { core, window }, node)
    }

    pub(super) fn realize_header(&mut self, node: &ResolvedNode) -> GtkControl {
        if let Some(end) = self.ends.remove(&node.id) {
            let mut built =
                Built::new(&end, TextSink::Kept).hosting(Slots::Flow(end.clone()), None);
            built.placed = false;
            return self.control(node, built);
        }
        let built = self.adopted_or(node, header_bar);
        self.control(node, built)
    }

    pub(super) fn realize_footer(&mut self, node: &ResolvedNode) -> GtkControl {
        // The footer of a dialog holds the buttons that answer it ([`GtkProfile::role_at`]);
        // the footer of a window is a line.
        if matches!(
            node.parent
                .as_ref()
                .and_then(|parent| self.placed.get(parent)),
            Some((NodeKind::Dialog, _))
        ) {
            let row = flow(gtk4::Orientation::Horizontal);
            row.set_halign(native_align(container(node).buttons.unwrap_or(Align::End)));
            let built = Built::new(&row, TextSink::Kept).hosting(Slots::Flow(row.clone()), None);
            return self.control(node, built);
        }
        let label = line();
        let inset = px(GnomeHig.spacing(Spacing::Related));
        label.set_valign(native_align(container(node).align));
        label.set_margin_start(inset);
        label.set_margin_end(inset);
        self.control(node, Built::new(&label, TextSink::Label(label.clone())))
    }

    pub(super) fn realize_sidebar(&mut self, node: &ResolvedNode) -> GtkControl {
        let window = LayoutSpec::of(NodeKind::Window);
        let min_width = sidebar_width(&window, &self.table, 0, 0);
        let max_width = sidebar_width(&window, &self.table, u32::MAX, 0);
        let scaled = text_scaled;
        let (min_width, max_width) = (scaled(min_width), scaled(max_width));
        self.control(node, sidebar(min_width, max_width))
    }

    /// A row of the sidebar's list, as GTK draws a navigation sidebar: a `GtkListBoxRow` whose
    /// label names it, at least the table's navigation row height tall whatever the session
    /// font. A press is its activation (Enter, Space, a click).
    pub(super) fn realize_nav_item(&mut self, node: &ResolvedNode) -> GtkControl {
        let send = Rc::new(self.reporter(node));
        let height = px(self.table.metric(Measure::NavRowHeight));
        let built = if let Some(built) = self.adopted(node) {
            built
        } else {
            let symbol = self.symbol_widget(node);
            let glyph = symbol
                .as_ref()
                .map(|(area, _)| area.clone().upcast())
                .or_else(|| icon_glyph(node.symbol));
            let label = line();
            let row = gtk4::ListBoxRow::builder()
                .activatable(true)
                .height_request(height)
                .build();
            if let Some(glyph) = glyph {
                let content = gtk4::Box::new(gtk4::Orientation::Horizontal, row_gap());
                content.append(&glyph);
                content.append(&label);
                row.set_child(Some(&content));
            } else {
                row.set_child(Some(&label));
            }
            // The keys reach the row through its `activate` signal; a click reaches the list,
            // which activates the row without it, so the row hears the click itself.
            row.connect_activate({
                let send = Rc::clone(&send);
                move |_| send(Edit::Press)
            });
            let click = gtk4::GestureClick::new();
            click.connect_released(move |_, _, _, _| send(Edit::Press));
            row.add_controller(click);
            let mut built = Built::new(&row, TextSink::Titled(label, row.clone().upcast()));
            built.symbol = symbol;
            built
        };
        self.control(node, built)
    }

    /// The line between rows of the sidebar's list: a `GtkSeparator` in a row the list never
    /// selects, activates or focuses, out of the accessibility tree. The row is only as tall as
    /// the line. The gap above it and the gap under it are the look's sidebar rule, written as
    /// margins when the list lays the row out — not the list's own gap.
    pub(super) fn realize_separator(&mut self, node: &ResolvedNode) -> GtkControl {
        let thickness = px(self.table.sidebar_separator().1);
        let built = self.adopted_or(node, move || {
            let line = gtk4::Separator::new(gtk4::Orientation::Horizontal);
            line.set_accessible_role(gtk4::AccessibleRole::Presentation);
            line.set_valign(gtk4::Align::Center);
            line.set_size_request(-1, thickness);
            let row = gtk4::ListBoxRow::builder()
                .activatable(false)
                .selectable(false)
                .focusable(false)
                .can_focus(false)
                .accessible_role(gtk4::AccessibleRole::Presentation)
                .child(&line)
                .css_classes([ROW_CLASS])
                .build();
            let mut built = Built::new(&row, TextSink::Kept).controlled_by(&line);
            built.native = Some(line.upcast());
            built
        });
        self.control(node, built)
    }

    pub(super) fn realize_search(&mut self, node: &ResolvedNode) -> GtkSearch {
        let built = self.adopted_or(node, search_entry);
        self.search_of(node, built)
    }

    pub(super) fn realize_page(&mut self, node: &ResolvedNode) -> GtkControl {
        // The core's `max_width` names the column inside the page padding, which stands outside it.
        let hint = child(node);
        let pad = match container(node).pad {
            Some(Inset::Space(name)) => 2 * self.table.spacing(name),
            _ => 0,
        };
        let widest = hint
            .max_width_name
            .map(|name| self.table.metric(name) + pad);
        self.control(node, page(widest, hint.centered))
    }

    pub(super) fn realize_group(&mut self, node: &ResolvedNode) -> GtkControl {
        // The core declares the frame: a titled list of rows or a bare
        // arrangement. `wrap` and the title only pick which bare widget draws it: a flow of
        // lines, with the heading over it or without.
        let titled = node.text.as_deref().is_some_and(|text| !text.is_empty());
        let in_card = node
            .parent
            .as_ref()
            .and_then(|parent| self.placed.get(parent))
            .is_some_and(|(kind, _)| *kind == NodeKind::Card);
        let in_row = node
            .parent
            .as_ref()
            .and_then(|parent| self.placed.get(parent))
            .is_some_and(|(kind, _)| *kind == NodeKind::ListRow);
        let in_list_or_fold = node
            .parent
            .as_ref()
            .and_then(|parent| self.placed.get(parent))
            .is_some_and(|(kind, _)| matches!(kind, NodeKind::List | NodeKind::Fold));
        let is_framed =
            DrawnValues::frames_vertical_group(node.frame, container(node).axis, in_card);
        let orientation = if container(node).axis == Axis::Horizontal {
            gtk4::Orientation::Horizontal
        } else {
            gtk4::Orientation::Vertical
        };
        let gap = container(node).gap.map_or(0, |g| px(self.table.spacing(g)));
        let built = if is_framed {
            let frame = (self.group_frame)(node.heading);
            frame
                .heading
                .set_size_request(-1, px(self.table.metric(Measure::GroupTitleBand)));
            frame
                .rows
                .update_relation(&[gtk4::accessible::Relation::LabelledBy(&[frame
                    .heading
                    .upcast_ref()])]);
            let GroupFrame {
                root,
                heading,
                rows,
            } = frame;
            if let Some(root_box) = root.downcast_ref::<gtk4::Box>() {
                root_box.set_spacing(px(self.table.spacing(Spacing::Heading)));
            }
            Built::new(&root, TextSink::Label(heading))
                .controlled_by(&rows)
                .hosting(Slots::Rows(rows), None)
        } else if let Some((least, columns)) = container(node).grid {
            let (built, wrap, track) = grid_group(least, columns, titled.then_some(node.heading));
            self.grids.borrow_mut().insert(
                node.id.clone(),
                Gridded {
                    wrap: wrap.downgrade(),
                    track,
                    least,
                    columns,
                    drawn: Rc::clone(&node.drawn),
                    compact: node.compact,
                },
            );
            built
        } else if container(node).wrap && titled {
            let built = titled_wrapping_group(node.heading);
            if node.look == Look::FormHeading {
                form_heading(&built);
            }
            built
        } else if titled && node.look == Look::FormHeading && container(node).axis == Axis::Vertical
        {
            // The heading of a part of a form over its lines, with no frame of its own.
            let built = titled_card_group(node.heading);
            form_heading(&built);
            built
        } else if titled
            && in_card
            && node.frame == DeclaredFrame::Framed
            && container(node).axis == Axis::Vertical
        {
            let built = titled_card_group(node.heading);
            if let (Look::FormRow, TextSink::Label(title)) = (node.look, &built.text) {
                title.add_css_class(ROW_TITLE_CLASS);
            }
            if let (None, TextSink::Label(title)) = (node.heading, &built.text) {
                // A plain title over its options, as a legend: it starts where they start,
                // past the start pad of the group, and reads in the weight of a group heading.
                title.set_margin_start(match container(node).pad {
                    Some(Inset::Space(name) | Inset::Start(name)) => px(self.table.spacing(name)),
                    Some(Inset::Metric(name)) => px(self.table.metric(name)),
                    Some(Inset::Drawn { inline, .. }) => px(inline),
                    None => 0,
                });
                common::weight(
                    title,
                    gtk4::pango::Weight::__Unknown(i32::from(node.heading_weight(3).css())),
                );
            }
            built
        } else if container(node).axis == Axis::Horizontal
            && (container(node).wrap || in_row && child(node).compact == Compact::Stack)
        {
            // A row's controls that stack in the compact form flow instead: the key caps and
            // "Alterar" share a line and "Mais…" wraps under them at the start.
            let built = wrapping_group();
            if in_row {
                built.root.add_css_class("tessera-controls-wrap");
            }
            built
        } else {
            // A name the core keeps on one line ends in an ellipsis: nothing drops under it.
            let built = bare_group_with_name(
                node.heading,
                node.text.as_deref(),
                orientation == gtk4::Orientation::Horizontal && child(node).lines.is_none(),
            );
            if let Some(content) = built.root.downcast_ref::<gtk4::Box>() {
                content.set_orientation(orientation);
                content.set_spacing(gap);
                if child(node).compact == Compact::Stack && container(node).axis == Axis::Horizontal
                {
                    stack_line(content, self.compact.get());
                    self.lines.borrow_mut().push(content.downgrade());
                }
            }
            built
        };
        // A list or fold writes the gap before a row on the widget it holds, and a group whose widget
        // is its own flow leaves its top and start margins to that write: a group that pads
        // itself in a list (`.empty`) stands in a box of its own, so its pad keeps all four sides.
        let built = if in_list_or_fold && container(node).pad.is_some() {
            padded(built)
        } else {
            built
        };
        // A group's title reads in the weight of every heading of its level, whatever weight the
        // theme gives its heading class; the heading of a part of a form keeps its own style.
        if let (Some(level), TextSink::Label(heading)) = (node.heading, &built.text)
            && node.look != Look::FormHeading
        {
            common::weight(
                heading,
                gtk4::pango::Weight::__Unknown(i32::from(
                    node.heading_weight(level as u8 + 1).css(),
                )),
            );
        }
        if let TextSink::Label(heading) = &built.text {
            limit_lines(heading, node);
        }
        if let Some(name) = node
            .accessible_name
            .as_deref()
            .filter(|name| !name.is_empty())
        {
            built.root.set_accessible_role(gtk4::AccessibleRole::Group);
            name_control(&built.root, name);
        }
        if node.look == Look::Reach {
            built.root.add_css_class("tessera-reach");
        }

        if node.look == Look::Verdict {
            built.root.add_css_class("tessera-verdict");
            set_verdict_role_class(&built.root, node);
        }
        // The rule above a group. A look with a top of its own (`DrawnValues::look_top`) pads the
        // room under it in the stylesheet, a row of a card pads itself (`.row.stack`), and any
        // other group keeps the pad it declares.
        let hint = child(node);
        let pads = hint.ruled && node.drawn.look_top(node.look) == 0;
        let built = match hint.divider_pad.filter(|_| pads) {
            Some(pad) => under_rule(built, px(self.table.spacing(pad))),
            None => built,
        };
        if hint.ruled {
            built.root.add_css_class(match node.look {
                Look::Knobs => "tessera-knobs-divided",
                Look::Actions => "tessera-actions-divided",
                _ => DIVIDED_CLASS,
            });
        }
        if matches!(node.look, Look::Segmented | Look::Levels) {
            built
                .root
                .add_css_class(AREA_SEGMENT_STYLE.trim_start_matches('.'));
            // The segments arrive after the group: the host keeps one line per segment count.
            if let Some(host) = built.host.as_ref() {
                host.set_segmented();
            }
        }
        // The monitors of the Areas page are boxes in a row, drawn by the stylesheet, each at
        // the size the core gives its monitor ([`Self::realize_chip`]).
        if let Some(topology) = &node.monitor_topology {
            built.root.add_css_class("tessera-mon-nodes");
            built.root.set_halign(gtk4::Align::Start);
            built.root.set_hexpand(false);
            self.topologies.insert(node.id.clone(), topology.clone());
        }
        if node.look == Look::MonitorScopeHead {
            built.root.add_css_class("tessera-mon-head");
        }
        self.control(node, built)
    }

    pub(super) fn realize_fold(&mut self, node: &ResolvedNode) -> GtkControl {
        let built = fold_of(node.heading);
        // The press only asks: the core flips the state and builds the tree again.
        let send = self.reporter(node);
        if let TextSink::Fold(fold) = &built.text {
            fold.toggle.connect_clicked(move |_| send(Edit::Press));
            // The header is a row high whether the fold is open or closed: the card's row height
            // reaches the toggle only while the body below it adds nothing.
            fold.toggle
                .set_size_request(-1, px(self.table.metric(Measure::MinRowHeight)));
            // The header is the control a search lands on: it is found under `<fold>/toggle`.
            self.widgets
                .insert(node.id.child("toggle"), fold.toggle.clone().upcast());
            self.controls
                .insert(node.id.child("toggle"), fold.toggle.clone().upcast());
            // The title stands at the start of the header, in the weight the core gives the
            // header's name; its note reads in the regular weight: a button's label is bold.
            fold.title.set_xalign(0.0);
            if let Some(header) = child(node).header {
                common::weight(
                    &fold.title,
                    gtk4::pango::Weight::__Unknown(i32::from(header.name_weight.css())),
                );
                common::weight(
                    &fold.summary,
                    gtk4::pango::Weight::__Unknown(i32::from(Weight::Regular.css())),
                );
            }
        }
        // A fold in a ruled list carries the divider above it, as the rows beside it do.
        if child(node).ruled {
            built.root.add_css_class("tessera-divided");
        }
        // A fold the core declares `Carded` (the base combinations) is one card: the card's
        // fill, outline and radius around its header and body, with no padding of its own.
        if node.look == Look::Carded {
            built.root.add_css_class(CARD_CLASS);
            built.root.add_css_class("tessera-card-bare");
            if container(node).flush {
                built.root.add_css_class("tessera-flush");
            }
        }
        self.control(node, built)
    }

    pub(super) fn realize_card(&mut self, node: &ResolvedNode) -> GtkCard {
        let interactive = node.look.pressable_card();
        // A card that shows whether it is chosen is a toggle; the others are plain buttons.
        let mut built = card(interactive.then_some(match node.state {
            tessera_ui::toolkit::component::NodeState::None => gtk4::AccessibleRole::Button,
            _ => gtk4::AccessibleRole::ToggleButton,
        }));
        match node.look {
            tessera_ui::toolkit::component::Look::AreaCard => {
                built.root.add_css_class("tessera-area-card")
            }
            tessera_ui::toolkit::component::Look::ShortcutRow => {
                built.root.add_css_class("tessera-shortcut-row")
            }
            tessera_ui::toolkit::component::Look::CatalogCard => {
                built.root.add_css_class("tessera-catalog-card")
            }
            tessera_ui::toolkit::component::Look::Catalog => {
                built.root.add_css_class("tessera-catalog")
            }
            tessera_ui::toolkit::component::Look::Identity => {
                built.root.add_css_class("tessera-identity")
            }
            Look::MonitorScope => built.root.add_css_class("tessera-mon-scope"),
            Look::Tester => built.root.add_css_class("tessera-tester"),
            Look::Detail => built.root.add_css_class("tessera-detail"),
            // A health card leads with the glyph of its level (`.health-card .ic`).
            Look::StatusBanner => {
                built.root.add_css_class("tessera-health-card");
                built.root.add_css_class(match node.level {
                    Level::Info => "tessera-level-info",
                    Level::Success => "tessera-level-success",
                    Level::Warning => "tessera-level-warning",
                    Level::Failure => "tessera-level-failure",
                });
                // The text block stands centred beside the glyph.
                if let Some(content) = built.root.first_child() {
                    content.set_valign(gtk4::Align::Center);
                }
                let symbol = self.symbol_widget(node);
                let glyph = symbol
                    .as_ref()
                    .map(|(area, _)| area.clone().upcast())
                    .or_else(|| icon_glyph(node.symbol));
                built.symbol = symbol;
                if let (Some(glyph), Some(root)) = (glyph, built.root.downcast_ref::<gtk4::Box>()) {
                    glyph.set_valign(gtk4::Align::Center);
                    root.prepend(&glyph);
                }
            }
            // A card that declares no padding holds rows that pad themselves (`.list`).
            _ if container(node).pad_name.is_none() => {
                built.root.add_css_class("tessera-card-bare")
            }
            _ => {}
        }
        // A card its container places flush keeps no outer margin (`LayoutSpec::flush`).
        if container(node).flush {
            built.root.add_css_class("tessera-flush");
        }
        if interactive {
            attach_press(&built.root, Rc::new(self.reporter(node)));
        }
        if node.look == Look::AreaCard && node.id.key("card").is_some() {
            attach_drop(
                &built.root,
                node.id.clone(),
                Rc::clone(&self.moves),
                Rc::clone(&self.sink),
            );
        }
        let core = self.core(node, built);
        finished(GtkCard { core }, node)
    }

    pub(super) fn realize_list(&mut self, node: &ResolvedNode) -> GtkList {
        let mut built = self
            .adopted(node)
            .unwrap_or_else(|| rows(gtk4::SelectionMode::None));
        if child(node).scrolls {
            let list = built.root.clone();
            let scrolled = gtk4::ScrolledWindow::builder()
                .hscrollbar_policy(gtk4::PolicyType::Never)
                .vexpand(true)
                .valign(gtk4::Align::Fill)
                .propagate_natural_height(false)
                .child(&list)
                .build();
            built.root = scrolled.upcast();
            built.native = Some(list);
        }
        if node.look == Look::Boxed {
            built.root.add_css_class("tessera-boxed");
        }
        // The rows of a list the core draws as one card (`.list`), or a list in a card of its
        // own (an empty one, `.list > .empty`): the look gives this class its fill, outline and
        // radius.
        if matches!(node.look, Look::RowList | Look::Carded) {
            built.root.add_css_class("tessera-window-list");
        }
        // The fill of a row at an end of a card stays inside the round corners of the card.
        if matches!(node.look, Look::Boxed | Look::RowList | Look::Carded) {
            built.root.set_overflow(gtk4::Overflow::Hidden);
        }
        let core = self.core(node, built);
        finished(GtkList { core }, node)
    }

    pub(super) fn realize_list_row(&mut self, node: &ResolvedNode) -> GtkControl {
        let cycle = node.look == tessera_ui::toolkit::component::Look::CycleRow;
        let windows = matches!(
            node.look,
            tessera_ui::toolkit::component::Look::WindowRow
                | tessera_ui::toolkit::component::Look::RuleRow
        );
        let built = if cycle {
            self.adopted_or(node, cycle_row)
        } else if windows {
            self.adopted_or(node, window_row)
        } else {
            self.adopted_or(node, list_row)
        };
        if cycle {
            attach_press(&built.root, Rc::new(self.reporter(node)));
            attach_reorder(&built.root, node.id.clone(), Rc::clone(&self.sink));
        }
        if node.look == Look::WindowRow
            && let Some(dragged) = dragged_window(&node.id)
        {
            attach_drag(&built.root, dragged);
        }
        if node.look == tessera_ui::toolkit::component::Look::RuleRow
            && child(node).compact == Compact::Wrap
            && let Some(line) = built.root.first_child().and_downcast::<gtk4::Box>()
        {
            crate::peers::inline_flow::InlineFlow::apply_row(&line);
        }
        if node.look == tessera_ui::toolkit::component::Look::ShortcutRow {
            built.root.add_css_class("tessera-shortcut-row");
        }
        // A row to read is never lower than the core says; its text and key caps can make it higher.
        if node.look == Look::ReadRow
            && let Some(least) = node
                .drawn
                .look_box(node.look)
                .and_then(|boxed| boxed.min_height)
        {
            built.root.set_size_request(-1, px(least));
        }
        // A row the core draws boxed (`rows::row_look`) is framed like a boxed list.
        if node.look == Look::Boxed {
            built.root.add_css_class("tessera-boxed");
        }
        // A rule over the row, as the core declares it (`.list > .row + .row`).
        if child(node).ruled {
            built.root.add_css_class(DIVIDED_CLASS);
        }
        // The title of a row names the control the row draws its caption for (the core's
        // `row_captions`), however its group is framed.
        if let TextSink::Titled(title, _) = &built.text {
            // The title reads in the weight the core declares for a row title, whatever kind of
            // row holds it.
            common::weight(
                title,
                gtk4::pango::Weight::__Unknown(i32::from(child(node).weight.css())),
            );
            self.titles.insert(node.id.clone(), title.downgrade());
        }
        self.control(node, built)
    }
}

/// `built` in a box of its own: the box takes the margins its parent writes, and the flow
/// inside keeps the margins of its own pad.
fn padded(mut built: Built) -> Built {
    let outer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    outer.append(&built.root);
    built.root = outer.upcast();
    if let Some(host) = built.host.as_ref() {
        host.own_flow.set(false);
    }
    built
}

/// `built` across the whole width of a box of its own, `room` under the top edge that draws the
/// rule.
fn under_rule(built: Built, room: i32) -> Built {
    built.root.set_halign(gtk4::Align::Fill);
    built.root.set_margin_top(room);
    padded(built)
}
