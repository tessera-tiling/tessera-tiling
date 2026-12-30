// SPDX-License-Identifier: GPL-3.0-or-later
//! Window names, status tags and actions on the Areas page.

use super::*;

impl Painter<'_, '_> {
    /// D6: a window of the Areas list. Wide, what the row says and what it offers share one
    /// line; narrow, the offers stand on a second line, indented under the names. A bare check
    /// box keeps no least width, so the icon stays beside it, and the controls are the bare
    /// pop-up and button, not rows that repeat their title.
    pub(super) fn window_row(&self, node: &TreeNode) -> View {
        // The indent of the second line: check box, gap and icon of the first (D6).
        let second_line_indent = f64::from(Win32Translation.spacing(Spacing::CompactIndent));
        let part = |suffix: &str| {
            node.children
                .iter()
                .find(|c| c.id.to_string().ends_with(suffix))
        };
        let (Some(says), Some(controls)) = (part("/says"), part("/controls")) else {
            return StackPanel::new().keyed_children(self.children(node)).into();
        };
        let said = self.window_description(says);
        let offers = StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(self.gap(controls))
            .keyed_children(controls.children.iter().map(|child| {
                KeyedView::new(child.id.to_string(), self.named(child, self.part(child)))
            }));
        match tessera_ui::toolkit::layout::window_row_form(self.compact) {
            tessera_ui::toolkit::layout::WindowRowForm::StackedWithIndent => StackPanel::new()
                .spacing(self.gap(node))
                .keyed_children([
                    KeyedView::new("says", said),
                    KeyedView::new(
                        "controls",
                        Border::new()
                            .margin(Thickness::new(second_line_indent, 0.0, 0.0, 0.0))
                            .content(offers),
                    ),
                ])
                .into(),
            tessera_ui::toolkit::layout::WindowRowForm::Inline => Grid::new()
                .columns([GridLength::Star(1.0), GridLength::Auto])
                .column_spacing(self.gap(node))
                .keyed_children([
                    KeyedView::new("says", Border::new().grid_column(0).content(said)),
                    KeyedView::new(
                        "controls",
                        Border::new()
                            .grid_column(1)
                            .vertical_alignment(VerticalAlignment::Center)
                            .content(offers),
                    ),
                ])
                .into(),
        }
    }

    fn window_description(&self, says: &TreeNode) -> View {
        let mut parts = says.children.as_slice();
        let gap = self.gap(says);
        // Many translated status tags can exhaust even a line without the move controls.
        let tags = if let Some(first) = tessera_ui::toolkit::layout::window_tag_wrap_start(
            says,
            self.compact,
            tessera_ui::toolkit::layout::RowMeasure {
                room: self.room.get(),
                gap: gap as u32,
                min_text: Win32Translation.metric(Measure::MinTextWidth),
            },
            || self.fixed_width(says),
        ) {
            let mut tags = says.clone();
            tags.children = tags.children.split_off(first);
            tags.layout = LayoutSpec {
                wrap: true,
                ..says.layout
            };
            parts = &parts[..first];
            Some(self.group(&tags))
        } else {
            None
        };
        let columns = parts.iter().map(|child| match self.child_hint(child).size {
            SizeRule::Fill => GridLength::Star(1.0),
            _ => GridLength::Auto,
        });
        let cells: Vec<KeyedView> = parts
            .iter()
            .enumerate()
            .map(|(column, child)| {
                let view = match child.kind {
                    NodeKind::Switch => {
                        let check = CheckBox::new()
                            .min_width(0.0)
                            .is_checked(matches!(child.state, NodeState::Checked(true)))
                            .is_enabled(child.enabled)
                            .automation_name(self.spoken(child))
                            .automation_help_text(self.help(child))
                            .on_is_checked_changed({
                                let id = child.id.clone();
                                self.context.callback(move |on: Option<bool>| {
                                    Message::Control(
                                        id.clone(),
                                        Edit::Toggle(on.unwrap_or_default()),
                                    )
                                })
                            });
                        let check = match &self.focus_button {
                            Some((target, reference)) if *target == child.id => {
                                check.element_ref(*reference)
                            }
                            _ => check,
                        };
                        self.named(child, check.into())
                    }
                    _ => self.member(child, &says.children),
                };
                KeyedView::new(
                    child.id.to_string(),
                    Border::new()
                        .grid_column(column as i32)
                        .vertical_alignment(VerticalAlignment::Center)
                        .content(view),
                )
            })
            .collect();
        let said = Grid::new()
            .columns(columns)
            .column_spacing(gap)
            .keyed_children(cells);
        match tags {
            None => said.into(),
            Some(tags) => StackPanel::new()
                .spacing(gap)
                .keyed_children([KeyedView::new("names", said), KeyedView::new("tags", tags)])
                .into(),
        }
    }
}
