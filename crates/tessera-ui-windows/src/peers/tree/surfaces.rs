// SPDX-License-Identifier: GPL-3.0-or-later
//! Dialogs, sheets, cards and folds.

use super::*;
use tessera_ui::toolkit::names::ColorSpec;

impl Painter<'_, '_> {
    /// A dialog: the title at the start of its line and its close button at the end, then the
    /// body. The native `ContentDialog` is the frame, so no card is drawn inside it.
    pub(super) fn dialog(&self, node: &TreeNode) -> View {
        let close = node
            .id
            .child(tessera_ui::preferences::pages::dialogs::CLOSE_KEY);
        let hint = self.child_hint(node);
        let footer = node
            .children
            .iter()
            .find(|child| hint.scrolls && child.kind == NodeKind::Footer);
        let mut body = node.clone();
        body.children
            .retain(|child| child.id != close && footer.is_none_or(|footer| child.id != footer.id));
        let mut header = vec![KeyedView::new(
            "title",
            self.heading_text(
                node,
                Win32Translation::FONT_PIXELS,
                DrawnValues::for_design(Design::Windows).page_heading_weight,
            )
            .vertical_alignment(VerticalAlignment::Center),
        )];
        if let Some(button) = node.children.iter().find(|child| child.id == close) {
            header.push(KeyedView::new(
                "close",
                Border::new().grid_column(1).content(self.node(button)),
            ));
        }
        let header = KeyedView::new(
            "header",
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .keyed_children(header),
        );
        let outer_room = self.room.get();
        if let SizeRule::Metric(width) = hint.size {
            let padding = self
                .table
                .spacing(self.container_hint(node).pad_name.unwrap_or(Spacing::Tight));
            self.room.set(
                outer_room
                    .min(self.table.metric(width))
                    .saturating_sub(2 * padding),
            );
        }
        let body = self.in_card_group(&body);
        let footer = footer.map(|node| {
            KeyedView::new("footer", Border::new().grid_row(2).content(self.node(node)))
        });
        self.room.set(outer_room);
        let (body, rows) = if hint.scrolls {
            (
                KeyedView::new("body", ScrollViewer::new().grid_row(1).content(body)),
                [GridLength::Auto, GridLength::Star(1.0), GridLength::Auto],
            )
        } else {
            (
                KeyedView::new("body", Border::new().grid_row(1).content(body)),
                [GridLength::Auto; 3],
            )
        };
        // ContentDialog moves focus to its first tabbable control when the popup opens.
        // The declared initial field precedes the close button in focus order, not visually.
        let children = if self.focus.is_some() {
            [body, header]
        } else {
            [header, body]
        };
        Grid::new()
            .rows(rows)
            .row_spacing(spacing(&self.table, self.container_hint(node).title_gap))
            .min_height(f64::from(hint.min_height.unwrap_or(0)))
            .keyed_children(children.into_iter().chain(footer))
            .into()
    }

    /// A sheet hosted inside the window's `ContentDialog`: header with close button and scrollable
    /// body without an extra outer card border.
    pub(super) fn sheet(&self, node: &TreeNode) -> View {
        let close = node
            .id
            .child(tessera_ui::preferences::pages::dialogs::CLOSE_KEY);
        let mut body = node.clone();
        body.children.retain(|child| child.id != close);
        let mut header = Vec::new();
        if let Some(button) = node.children.iter().find(|child| child.id == close) {
            header.push(KeyedView::new(
                "close",
                Border::new().grid_column(1).content(self.node(button)),
            ));
        }
        let header = KeyedView::new(
            "header",
            Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .keyed_children(header),
        );
        let outer_room = self.room.get();
        let width = tessera_ui::toolkit::layout::dialog_size(&node.layout, &self.table).width;
        let padding = Win32Translation::CONTENT_DIALOG_INSET;
        let width = if width == 0 {
            outer_room
        } else {
            outer_room.min(width)
        };
        self.room.set(width.saturating_sub(2 * padding));
        let body = KeyedView::new(
            "body",
            ScrollViewer::new()
                .grid_row(1)
                .content(self.in_card_group(&body)),
        );
        self.room.set(outer_room);
        let grid = Grid::new()
            .rows([GridLength::Auto, GridLength::Star(1.0)])
            .row_spacing(spacing(&self.table, self.container_hint(node).title_gap))
            .min_height(f64::from(self.child_hint(node).min_height.unwrap_or(0)))
            .keyed_children([header, body]);
        let spoken = self.spoken(node);
        if spoken.is_empty() {
            grid.into()
        } else {
            Border::new().automation_name(spoken).content(grid).into()
        }
    }

    pub(super) fn card(&self, node: &TreeNode) -> View {
        // Under a group without a frame the card of rows is still the list, not a card.
        if !self.in_card.get() && is_row_list(node) {
            let gap = LayoutSpec::of(NodeKind::Group).gap;
            return self.row_cards(&node.children, spacing(&self.table, gap));
        }
        let drawn = DrawnValues::for_design(Design::Windows);
        let stroke = f64::from(drawn.card.border_width);
        // The card the page shows as chosen wears the accent; any other the card stroke. The
        // wider border takes its room from the padding: the content stays on the lines of the
        // cards beside it.
        let selected = drawn
            .selected_area_border(node.look, &node.state)
            .map(f64::from);
        let border = selected.unwrap_or(stroke);
        let card = Border::new()
            .padding(Thickness::uniform(self.padding(node) + stroke - border))
            .border_thickness(Thickness::uniform(border));
        let card = if selected.is_some() {
            card.border_brush(brand_color(accent()))
        } else {
            card.border_brush(card_stroke())
        };
        // The face is translucent: a second one over it would read lighter.
        let card = if self.on_card.get() {
            card
        } else {
            card.background(self.card_face())
        };
        let area_card = node.look == Look::AreaCard;
        let card = card.corner_radius(f64::from(drawn.card.radius)).content({
            let outer = self.in_area_card.replace(area_card);
            let under = self.on_card.replace(true);
            let content = self.in_card_group(node);
            self.on_card.set(under);
            self.in_area_card.set(outer);
            match self.symbol(node) {
                Some(image) => StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(f64::from(drawn.banner_icon_gap))
                    .keyed_children([
                        KeyedView::new("symbol", image),
                        KeyedView::new("content", content),
                    ])
                    .into(),
                None => content,
            }
        });
        let pressable = node.look.pressable_card();
        let card = if tessera_ui::toolkit::event::reorder::accepts_window_drop(node) {
            let id = node.id.clone();
            card.drop_policy(
                DragDropPolicy::new().text(DragDropAction::new(DragDropOperation::Move)),
            )
            .on_drop(self.context.callback(move |data: DroppedData| match data {
                DroppedData::Text(text) => Message::Drop(id.clone(), text),
                _ => Message::Drop(id.clone(), String::new()),
            }))
        } else {
            card
        };
        if pressable {
            let button = Button::new()
                .style(ButtonStyle::Subtle)
                .is_enabled(node.enabled)
                .automation_name(self.spoken(node))
                .on_click(self.unit(&node.id, Edit::Press))
                .content(card);
            let button = if node.look == Look::CatalogCard {
                button
                    .vertical_alignment(VerticalAlignment::Stretch)
                    .horizontal_content_alignment(HorizontalAlignment::Stretch)
                    .vertical_content_alignment(VerticalAlignment::Stretch)
            } else {
                button
            };
            return match &self.focus_button {
                Some((target, reference)) if *target == node.id => {
                    button.element_ref(*reference).into()
                }
                _ => button.into(),
            };
        }
        card.into()
    }

    pub(super) fn fold(&self, node: &TreeNode) -> View {
        let open = super::super::toggle_state(node.kind, false, &node.state).unwrap_or_default();
        let chevron = self.resolved.get(&node.id).and_then(|resolved| {
            let mut resolved = resolved.clone();
            if open {
                // A checked toggle fills with the accent, so that is the arrow's surface.
                resolved.surface_color = ColorSpec::role(Role::Accent);
            }
            symbol_image(
                &resolved,
                self.localizer,
                crate::platform::theme::contrast(),
            )
        });
        let title = KeyedView::new("title", TextBlock::new().text(self.text(node)));
        let header = self
            .toggle_button(node, open, node.id.child("toggle"))
            .content(
                StackPanel::new()
                    .orientation(Orientation::Horizontal)
                    .spacing(self.gap(node))
                    .keyed_children(
                        std::iter::once(title)
                            .chain(chevron.map(|image| KeyedView::new("chevron", image))),
                    ),
            );
        let mut views = vec![KeyedView::new("header", header)];
        if open {
            views.extend(self.children(node));
        }
        StackPanel::new()
            .spacing(self.gap(node))
            .keyed_children(views)
            .into()
    }
}
