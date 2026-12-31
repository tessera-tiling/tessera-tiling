// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout methods for group headers, framed groups and reorderable lists.

use super::*;
use tessera_ui::toolkit::event::reorder::{
    checked_order_row, cycle_selection, dragged, selects_cycle_row,
};

impl Painter<'_, '_> {
    /// The header line under the native title bar: the status line and the switch in core
    /// order, packed at the end of the line when the header trails. The switch keeps its own
    /// name for assistive technology; the line beside it is the only visible text.
    pub(in crate::peers::tree) fn header(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let hints = container_hints(node, self.compact, &drawn);
        let row = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(f64::from(
                self.table.spacing(hints.gap.unwrap_or(Spacing::Related)),
            ))
            .keyed_children(node.children.iter().map(|child| {
                KeyedView::new(
                    child.id.to_string(),
                    Border::new()
                        .vertical_alignment(cross_vertical(
                            hints.align,
                            self.child_hint(child).form_span,
                        ))
                        .content(self.part(child)),
                )
            }));
        Border::new()
            .padding(Thickness::uniform(self.padding(node)))
            .horizontal_alignment(if hints.trail {
                HorizontalAlignment::Right
            } else {
                HorizontalAlignment::Left
            })
            .content(row)
            .into()
    }

    /// The footer of a surface: a rule across its top, its reason and buttons under it.
    pub(in crate::peers::tree) fn footer(&self, node: &TreeNode) -> View {
        Border::new()
            .border_thickness(Thickness::new(
                0.0,
                f64::from(DrawnValues::TOP_DIVIDER_WIDTH),
                0.0,
                0.0,
            ))
            .border_brush(role(Role::Separator))
            .content(self.group(node))
            .into()
    }

    /// `view` under the line the core draws above a part that is not the first, with the space
    /// the core keeps between the two.
    pub(in crate::peers::tree) fn under_line(
        &self,
        index: usize,
        child: &TreeNode,
        hint: &ChildHint,
        view: View,
    ) -> View {
        if !hint.ruled || index == 0 {
            return view;
        }
        let drawn = DrawnValues::for_design(Design::Windows);
        let (line, pad) = match (drawn.look_top(child.look), hint.divider_pad) {
            (0, None) => return view,
            (0, Some(pad)) => (
                self.table.metric(Measure::Hairline),
                self.table.spacing(pad),
            ),
            (top, _) => (drawn.card.border_width, top - drawn.card.border_width),
        };
        Border::new()
            .border_thickness(Thickness::new(0.0, f64::from(line), 0.0, 0.0))
            .border_brush(role(Role::Separator))
            .padding(Thickness::new(0.0, f64::from(pad), 0.0, 0.0))
            .content(view)
            .into()
    }

    pub(in crate::peers::tree) fn in_card_group(&self, node: &TreeNode) -> View {
        let outer = self.in_card.replace(true);
        let view = self.group(node);
        self.in_card.set(outer);
        view
    }

    /// `.group`: the title over the rows, each row a card of its own (`.list > .row`).
    pub(in crate::peers::tree) fn framed_group(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        // The core's flush card of rows is the `.list`: its rows are the cards, not the card.
        let members: Vec<&TreeNode> = node
            .children
            .iter()
            .flat_map(|child| {
                if is_row_list(child) {
                    child.children.iter().collect()
                } else {
                    vec![child]
                }
            })
            .collect();
        let siblings: Vec<TreeNode> = members.iter().map(|child| (*child).clone()).collect();
        StackPanel::new()
            .spacing(f64::from(drawn.group_heading_gap))
            .keyed_children([
                KeyedView::new("heading", self.group_heading(node)),
                KeyedView::new("rows", self.row_cards(&siblings, self.gap(node))),
            ])
            .into()
    }

    /// `.list>.row`: the rows of a list `gap` apart, each a card of its own.
    pub(in crate::peers::tree) fn row_cards(&self, siblings: &[TreeNode], gap: f64) -> View {
        let rows: Vec<KeyedView> = siblings
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !paint::is_consumed_description(child, siblings)
            })
            .map(|child| {
                let view = self.member(child, siblings);
                // A flush row brings no padding: only the gap of its group sets it apart.
                let view: View = if is_row_card(child) && !self.container_hint(child).flush {
                    // A titled row paints its own picked fill.
                    let picked = picked_fill(child).filter(|_| child.look == Look::WindowRow);
                    let row = Border::new().content(view);
                    self.chrome(row, true, Some(child.look), picked)
                } else {
                    view
                };
                KeyedView::new(child.id.to_string(), view)
            })
            .collect();
        StackPanel::new().spacing(gap).keyed_children(rows).into()
    }

    /// A list the reader reorders: its rows are the items of a native `ListView` that drags
    /// them, and a drop goes back to the core as the dragged row and the row whose place it took.
    /// The children that are no row (the row that adds one) stay under the list, in place.
    pub(in crate::peers::tree) fn reorderable_list(&self, node: &TreeNode) -> View {
        let (rows, rest): (Vec<&TreeNode>, Vec<&TreeNode>) = node
            .children
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !paint::is_consumed_description(child, &node.children)
            })
            .partition(|child| child.kind == NodeKind::ListRow);
        let before: Vec<Key> = rows
            .iter()
            .map(|row| Key::from(row.id.to_string()))
            .collect();
        let ids: Vec<NodeId> = rows.iter().map(|row| row.id.clone()).collect();
        let sender = self.context.sender();
        let list = ListView::new()
            .automation_name(self.spoken(node))
            .can_drag_items(true)
            .can_reorder_items(true)
            .allow_drop(true)
            .items(rows.iter().map(|row| {
                let item = DataItem::new(row.id.to_string(), self.spoken(row))
                    .content(self.member(row, &node.children));
                match &self.focus_button {
                    Some((target, reference)) if *target == row.id => item.element_ref(*reference),
                    _ => item,
                }
            }))
            .on_reordered(move |after: Vec<Key>| {
                if let Some((from, to)) = dragged(&before, &after) {
                    let _ = sender.send(Message::Reorder(ids[from].clone(), ids[to].clone()));
                }
            });
        // Native selection covers keyboard and pointer input. Only cycle rows have a detail view.
        let selected = checked_order_row(&rows);
        let list = if selects_cycle_row(rows.first().copied()) {
            let targets: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
            let sender = self.context.sender();
            list.selection_mode(ListViewSelectionMode::Single)
                .selected_index(selected)
                .on_selection_changed(move |index: Option<usize>| {
                    if let Some((id, edit)) = cycle_selection(&targets, index) {
                        let _ = sender.send(Message::Control(id, edit));
                    }
                })
        } else {
            list.selection_mode(ListViewSelectionMode::None)
        };
        let mut views = vec![KeyedView::new("rows", list)];
        views.extend(
            rest.into_iter().map(|child| {
                KeyedView::new(child.id.to_string(), self.member(child, &node.children))
            }),
        );
        let frame = self.card_frame(Border::new());
        // shortcut: the `ListView` binding reports no focused item, so Alt + an arrow moves the
        // shown row (the one a press picks); track the focused item once the binding exposes it.
        let frame = match selected.map(|index| rows[index]) {
            Some(shown_row) => {
                let id = shown_row.id.clone();
                let sender = self.context.sender();
                frame.on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                    let mods = ChordMods {
                        control: info.modifiers.contains(InputModifiers::CONTROL),
                        alt: info.modifiers.contains(InputModifiers::ALT)
                            || info.status.is_menu_down,
                        shift: info.modifiers.contains(InputModifiers::SHIFT),
                        super_key: info.modifiers.contains(InputModifiers::WINDOWS),
                    };
                    order_arrow(info.key.0, mods)
                        .is_some_and(|arrow| sender.send(Message::Order(id.clone(), arrow)))
                }))
            }
            None => frame,
        };
        frame
            .content(StackPanel::new().keyed_children(views))
            .into()
    }

    /// The frame of a card: the drawn border, fill and radius, shared by boxed lists,
    /// boxed rows and framed groups.
    pub(in crate::peers::tree) fn card_frame(&self, row: Border) -> Border {
        let drawn = DrawnValues::for_design(Design::Windows);
        row.border_thickness(Thickness::uniform(f64::from(drawn.card.border_width)))
            .border_brush(card_stroke())
            .background(self.card_face())
            .corner_radius(f64::from(drawn.card.radius))
    }

    /// The fill of a card, as translucent as the core gives it: the backdrop of the window shows
    /// through. A contrast theme paints its own opaque surface.
    pub(in crate::peers::tree) fn card_face(&self) -> Color {
        let values = DrawnValues::for_design(Design::Windows).card.fill;
        let dark = is_dark();
        let spec = if dark { values.dark } else { values.light };
        let mut face = fill(spec.alpha(100), dark);
        if crate::platform::theme::contrast().is_none() {
            face.a = ((u32::from(spec.alpha) * 255 + 50) / 100) as u8;
        }
        face
    }

    /// The card of a row: the drawn border, fill, radius and the height of one row. `picked` lies
    /// over the fill and reaches the border.
    pub(in crate::peers::tree) fn chrome(
        &self,
        row: Border,
        full: bool,
        look: Option<Look>,
        picked: Option<Color>,
    ) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let look_box = look.and_then(|look| drawn.look_box(look));
        let (padding_inline, padding_block) = look_box.map_or(
            (drawn.card.padding_inline, drawn.card.padding_block),
            |value| (value.padding_inline, value.padding_block),
        );
        let sides = Thickness::new(
            f64::from(padding_inline),
            f64::from(padding_block),
            f64::from(padding_inline),
            f64::from(padding_block),
        );
        let row = row.padding(sides);
        if !full {
            return row.into();
        }
        let min_height = look_box
            .and_then(|value| value.min_height)
            .unwrap_or_else(|| self.table.metric(Measure::SingleRowHeight));
        let card = match picked {
            Some(fill) => {
                let radius = drawn.card.radius.saturating_sub(drawn.card.border_width);
                let row = row.background(fill).corner_radius(f64::from(radius));
                self.card_frame(Border::new()).content(row)
            }
            None => self.card_frame(row),
        };
        card.min_height(f64::from(min_height)).into()
    }
}

fn order_arrow(virtual_key: u32, mods: ChordMods) -> Option<tessera_ui::preferences::OrderArrow> {
    use tessera_ui::preferences::chord::NamedKey;
    use tessera_ui::toolkit::event::reorder::{DirectionalOrder, order_arrow};
    let key = match virtual_key {
        0x26 => NamedKey::Up,
        0x28 => NamedKey::Down,
        _ => return None,
    };
    order_arrow(key, mods, DirectionalOrder::Vertical)
}

#[test]
fn only_alt_with_up_or_down_asks_for_a_move() {
    use tessera_ui::preferences::OrderArrow;
    let alt = ChordMods {
        alt: true,
        ..ChordMods::default()
    };
    assert_eq!(order_arrow(0x26, alt), Some(OrderArrow::Up));
    assert_eq!(order_arrow(0x28, alt), Some(OrderArrow::Down));
    assert_eq!(order_arrow(0x26, ChordMods::default()), None);
    assert_eq!(order_arrow(0x25, alt), None);
    let alt_shift = ChordMods { shift: true, ..alt };
    assert_eq!(order_arrow(0x28, alt_shift), None);
}
