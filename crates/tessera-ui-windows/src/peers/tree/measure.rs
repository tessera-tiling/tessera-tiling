// SPDX-License-Identifier: GPL-3.0-or-later
//! The sizes, spacing and alignment a node is drawn at, and what a row or a recorder shows.

use super::*;
use tessera_ui::toolkit::layout::text_scaled_length;
use tessera_ui::toolkit::layout::{row_room, row_turns, widest_kept_run};
use tessera_ui::toolkit::recorder::ShortcutCaptureMachine;

/// The keys a resting recorder holds, one title per key cap; none while it listens or holds no
/// combination.
pub(super) fn recorder_keys(node: &TreeNode, localizer: &Localizer) -> Vec<String> {
    match &node.state {
        NodeState::Text(accelerator)
            if ShortcutCaptureMachine::shows_keys(
                node.recording,
                node.shortcut_action,
                !accelerator.is_empty(),
            ) =>
        {
            keycap_titles_on(ModifierNames::Win, accelerator, localizer)
        }
        _ => Vec::new(),
    }
}

/// What a recorder shows when it has no keys: the prompt while it listens, else the off text.
pub(super) fn recorder_caption(node: &TreeNode, localizer: &Localizer) -> String {
    match &node.state {
        NodeState::Text(_) if !node.recording => node.shortcut_empty_text(localizer),
        _ => node.shortcut_prompt(localizer),
    }
}

impl Painter<'_, '_> {
    /// Draw a row in the room its card leaves it. Change form only for this row and its
    /// descendants. The sidebar stays in place.
    pub(super) fn responsive_row(&self, node: &TreeNode) -> View {
        let drawn = DrawnValues::for_design(Design::Windows);
        let outer = self.room.get();
        let resolved = row_room(node, self.compact, outer, &drawn);
        let room = resolved.width;
        let compact = if !self.compact && row_turns(node, &self.table, outer) {
            true
        } else if resolved.formed {
            tessera_ui::toolkit::layout::responsive_row_stacks(
                self.compact,
                node.look,
                self.child_hint(node).compact,
                tessera_ui::toolkit::layout::RowMeasure {
                    room,
                    gap: self.gap(node) as u32,
                    min_text: self.table.metric(Measure::MinTextWidth),
                },
                || self.fixed_width(node),
                || {
                    node.children
                        .first()
                        .map_or(0, |first| self.fixed_width(first) + self.gap(first) as u32)
                },
            )
        } else {
            self.compact
        };
        self.room.set(room);
        let view = if compact == self.compact {
            self.inner(node)
        } else {
            let mut row = self.clone();
            row.compact = compact;
            row.inner(node)
        };
        self.room.set(outer);
        view
    }

    pub(super) fn fixed_width(&self, node: &TreeNode) -> u32 {
        let parts = node.children.iter().filter(|part| {
            shown(part, self.compact)
                && !takes_the_room(part)
                && !describes_row(&node.id, &part.id, part.kind)
        });
        parts
            .map(|child| self.part_width(child))
            .reduce(|a, b| a + self.gap(node) as u32 + b)
            .unwrap_or_default()
    }

    /// The width a part that fills a wrapping line and wraps itself counts with when the line
    /// breaks: its widest run that keeps together. `None` for any other part.
    pub(super) fn kept_run(&self, node: &TreeNode) -> Option<u32> {
        if self.child_hint(node).size != SizeRule::Fill || !self.container_hint(node).wrap {
            return None;
        }
        let parts: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|part| shown(part, self.compact))
            .collect();
        let widths: Vec<u32> = parts.iter().map(|part| self.part_width(part)).collect();
        Some(widest_kept_run(
            &widths,
            |_| self.gap(node) as u32,
            |index| self.child_hint(parts[index]).keeps_with_previous,
        ))
    }

    /// Measure the visible contents of a cluster, including the keys of a resting recorder.
    pub(super) fn part_width(&self, node: &TreeNode) -> u32 {
        let drawn = DrawnValues::for_design(Design::Windows);
        match node.kind {
            NodeKind::Group if self.container_hint(node).axis == Axis::Horizontal => {
                self.fixed_width(node)
            }
            NodeKind::ShortcutRecorder => {
                let keys = recorder_keys(node, self.localizer);
                if keys.is_empty() {
                    return chip_width(&recorder_caption(node, self.localizer));
                }
                let cap = DrawnValues::DEFAULT.keycap;
                let width = |s: &str| {
                    text::text_width(
                        s,
                        Win32Translation::FONT_PIXELS,
                        Weight::Regular.css().into(),
                    )
                };
                let join = width(tessera_ui::preferences::KEY_JOIN) + 2 * cap.gap;
                drawn.chip_padding
                    + keys
                        .iter()
                        .map(|key| {
                            width(key) + 2 * (cap.shape.padding_inline + cap.shape.border_width)
                        })
                        .reduce(|a, b| a + join + b)
                        .unwrap_or_default()
            }
            NodeKind::Choice if !self.child_hint(node).keeps_widest => {
                chip_width(&self.text(node)) + self.table.metric(Measure::ControlHeight)
            }
            NodeKind::Choice => {
                chip_width(&self.text(node)).max(self.table.metric(Measure::MinTextWidth))
            }
            NodeKind::Link if node.symbol.is_some() => {
                chip_width(&self.text(node))
                    + DesignValues::LINK_GLYPH_GAP
                    + self.table.metric(Measure::IconSide)
            }
            NodeKind::Switch | NodeKind::Diagram => self.table.metric(Measure::ControlHeight),
            NodeKind::TextField => self.table.metric(Measure::EntryMinWidth),
            NodeKind::MenuButton => {
                chip_width(&self.text(node)) + self.table.metric(Measure::ControlHeight)
            }
            _ => asked_width(node, &self.text(node), &self.table),
        }
    }
}

/// The width a chip asks for: its text measured by GDI at the size and weight of the button
/// text, and the padding of its button.
pub(super) fn chip_width(text: &str) -> u32 {
    let drawn = DrawnValues::for_design(Design::Windows);
    text::text_width(
        text,
        Win32Translation::FONT_PIXELS,
        Weight::Regular.css().into(),
    ) + drawn.chip_padding
}

/// The least width the core gives `node`, 0 where it names none.
pub(super) fn least_width(node: &TreeNode, table: &WinUiTranslation) -> u32 {
    let drawn = DrawnValues::for_design(Design::Windows);
    match child_hints(node, false, table, &drawn)
        .size
        .along(Axis::Horizontal)
    {
        SizeRule::AtLeast(name) => table.metric(name),
        _ => 0,
    }
}

/// The width `node` asks for on one line of a flow, `text` being what it shows: a sentence and a
/// heading take their text, a key cap its frame too, and any other part stands as a chip.
pub(super) fn asked_width(node: &TreeNode, text: &str, table: &WinUiTranslation) -> u32 {
    let drawn = DrawnValues::for_design(Design::Windows);
    let measured =
        |weight: Weight| text::text_width(text, Win32Translation::FONT_PIXELS, weight.css().into());
    match (node.kind, node.look) {
        (NodeKind::Info, Look::Keycap) => {
            let shape = drawn.keycap.shape;
            measured(Weight::Regular) + 2 * (shape.padding_inline + shape.border_width)
        }
        (NodeKind::Info, Look::Plain) => measured(child_hints(node, false, table, &drawn).weight),
        (NodeKind::Info | NodeKind::Note, Look::Help) => measured(Weight::Regular),
        (NodeKind::Group, Look::Headed) => measured(drawn.group_heading_weight),
        (NodeKind::Radio, _) => chip_width(text) + table.metric(Measure::RadioTitleInset),
        // A permission level: its face past the glyph of the radio button.
        (NodeKind::Chip, _) if least_width(node, table) > 0 => {
            let size = text_scaled_length(Win32Translation::FONT_PIXELS, text_scale());
            let face = text::text_width(text, size, Weight::Regular.css().into())
                + 2 * drawn.chip.padding_inline;
            (RADIO_LEAD + face).max(least_width(node, table))
        }
        _ => chip_width(text).max(least_width(node, table)),
    }
}

/// Whether `node` is a titled group whose rows are cards: the core frames it, it runs down
/// the page and no card already frames it.
pub(super) fn frames_rows(node: &TreeNode, in_card: bool, axis: Axis) -> bool {
    node.kind == NodeKind::Group
        && node.frame == GroupFrame::Framed
        && axis == Axis::Vertical
        && container_hints(node, false, &DrawnValues::for_design(Design::Windows))
            .grid
            .is_none()
        && !in_card
}

/// Whether `node` is the flush card of a group that holds nothing but rows.
pub(super) fn is_row_list(node: &TreeNode) -> bool {
    node.kind == NodeKind::Card
        && container_hints(node, false, &DrawnValues::for_design(Design::Windows)).flush
        && !node.children.is_empty()
        && node.children.iter().all(is_row_card)
}

/// The rows a list draws as a card each: what the core marks as a row of settings, and the
/// kinds that are rows; lists, notices, notes and nested groups bring their own frame or none.
pub(super) fn is_row_card(node: &TreeNode) -> bool {
    node.look == Look::FormRow
        || matches!(
            node.kind,
            NodeKind::Switch
                | NodeKind::Choice
                | NodeKind::Radio
                | NodeKind::Entry
                | NodeKind::TextField
                | NodeKind::Number
                | NodeKind::Color
                | NodeKind::ListRow
                | NodeKind::Fold
                | NodeKind::ShortcutRecorder
        )
}

pub(super) fn spacing(table: &WinUiTranslation, name: Option<Spacing>) -> f64 {
    name.map_or(0.0, |name| f64::from(table.spacing(name)))
}

pub(super) fn row_description_gap(table: &WinUiTranslation) -> f64 {
    f64::from(table.spacing(Spacing::RowDescription))
}

/// The controls at the end of a row (`.ctl`), the related gap apart.
pub(super) fn control_cluster(table: &WinUiTranslation, controls: Vec<KeyedView>) -> StackPanel {
    StackPanel::new()
        .orientation(Orientation::Horizontal)
        .spacing(spacing(table, Some(Spacing::Related)))
        .keyed_children(controls)
}

/// The title and the lines under it, the core's row-description gap apart.
pub(super) fn row_description_column(children: Vec<KeyedView>, gap: f64) -> StackPanel {
    StackPanel::new()
        .orientation(Orientation::Vertical)
        .spacing(gap)
        .keyed_children(children)
}

/// Whether a member of a shared horizontal row takes a star column instead of the width it asks
/// for: a part that fills, or text that wraps at a measure.
pub(super) fn takes_the_room(child: &TreeNode) -> bool {
    let hint = child_hints(
        child,
        false,
        &WinUiTranslation::default(),
        &DrawnValues::for_design(Design::Windows),
    );
    matches!(hint.size, SizeRule::Fill) || hint.wrap_at.is_some()
}

/// Maps the core's cross-axis alignment onto a horizontal container's vertical alignment.
pub(super) const fn cross_vertical(align: Align, span: Span) -> VerticalAlignment {
    if matches!(span, Span::Full) {
        return VerticalAlignment::Stretch;
    }
    match align {
        Align::Start => VerticalAlignment::Top,
        Align::Center => VerticalAlignment::Center,
        Align::End => VerticalAlignment::Bottom,
        Align::Stretch => VerticalAlignment::Stretch,
    }
}

/// Maps the core's cross-axis alignment onto a vertical container's horizontal alignment.
pub(super) const fn cross_horizontal(align: Align, span: Span) -> HorizontalAlignment {
    if matches!(span, Span::Full) {
        return HorizontalAlignment::Stretch;
    }
    match align {
        Align::Start => HorizontalAlignment::Left,
        Align::Center => HorizontalAlignment::Center,
        Align::End => HorizontalAlignment::Right,
        Align::Stretch => HorizontalAlignment::Stretch,
    }
}

/// The call to action of a surface takes the accent fill (Fluent `AccentButtonStyle`); a
/// button that only draws its symbol is the prototype's flat icon button (`.btn.icon`), the
/// Fluent `SubtleButtonStyle`, also used for borderless text buttons.
pub(super) const fn button_style(prominent: bool, icon_only: bool, look: Look) -> ButtonStyle {
    if icon_only || matches!(look, Look::Borderless) {
        ButtonStyle::Subtle
    } else if prominent {
        ButtonStyle::Accent
    } else {
        ButtonStyle::Default
    }
}

/// Where a banner's button stands across the bar: at the end its layout names, never stretched.
pub(super) const fn action_alignment(buttons: Option<Align>) -> HorizontalAlignment {
    match buttons {
        Some(align) => cross_horizontal(align, Span::Content),
        None => HorizontalAlignment::Left,
    }
}

/// Reserve the intrinsic band even across separate card frames. An automatic
/// grid row can grow beyond this minimum when WinUI wraps its text.
pub(super) fn shared_minima(
    root: &TreeNode,
    compact: bool,
) -> std::collections::HashMap<NodeId, u32> {
    let drawn = DrawnValues::for_design(Design::Windows);
    let table = WinUiTranslation::default();
    paint::shared_heights(root, compact, |part| {
        let minimum = child_hints(part, compact, &table, &drawn)
            .min_height
            .unwrap_or_default();
        let natural = if let Some(frame) = &part.preview {
            preview_width(part, frame) * frame.aspect
        } else if part.heading.is_some() {
            drawn.group_heading_line_height
        } else {
            0.0
        };
        minimum.max(natural.ceil() as u32)
    })
}
