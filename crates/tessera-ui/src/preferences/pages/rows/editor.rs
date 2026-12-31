// SPDX-License-Identifier: GPL-3.0-or-later
//! The node that edits the control of a row: a switch, a number, an entry, a button, a
//! pop-up of its options or a column of radios.

use crate::preferences::edit::{ControlId, action_of, slider_bounds};
use crate::toolkit::component::{
    ChoiceOption, Look, NodeKind, NodeState, NumberState, Symbol, TextArg, TextRef, TreeNode,
};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, LayoutSpec, SizeRule, Weight};
use crate::toolkit::names::{Measure, Spacing};
use crate::view_model::{ControlKind, SectionControlDescriptor};

/// The text of the node that edits `control`: a button says what it does, so it carries
/// the words of the action; every other control shows the title of its row.
fn button_text(control: &SectionControlDescriptor, title: &TextRef) -> TextRef {
    if control.kind == ControlKind::Action
        && let Some((button, _)) = action_of(&control.id)
    {
        return TextRef::new(button);
    }
    title.clone()
}

/// Whether the node that edits `control` is a column of radios: a radio control within the
/// profile's few options. A choice control is never one. The column's group carries the title of
/// the row as its first line, as the fieldset carries its legend, so the row shows
/// the title no more.
pub(super) fn radios_column(control: &SectionControlDescriptor, few: usize) -> bool {
    control.kind == ControlKind::Radio && control.options.len() <= few
}
/// The value of a number control and the text its box shows in place of it: a fraction read
/// from the configuration (a resize step of `2.5`) rests at the nearest whole value and shows as
/// it is, so the page never hides what is saved.
fn whole_value(text: &str) -> Option<(u32, Option<String>)> {
    if let Ok(value) = text.parse() {
        return Some((value, None));
    }
    let fraction: f64 = text
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite() && *value >= 0.0)?;
    Some((fraction.round() as u32, Some(text.to_owned())))
}

/// The node that edits `control`, named by `title`. A column of radios names itself (see
/// [`radios_column`]); every other node shows the title as its own text.
pub(super) fn control_node(
    row: &NodeId,
    control: &SectionControlDescriptor,
    title: TextRef,
    few: usize,
) -> TreeNode {
    let id = &row.child("control");
    if radios_column(control, few) {
        return radios(id, control, title);
    }
    if matches!(control.kind, ControlKind::Choice | ControlKind::Radio)
        && !control.options.is_empty()
    {
        return popup(id, control, title);
    }
    let (kind, state) = match control.kind {
        ControlKind::Toggle => (
            NodeKind::Switch,
            control
                .value
                .parse()
                .map_or(NodeState::None, NodeState::Checked),
        ),
        ControlKind::Choice => (NodeKind::Choice, NodeState::None),
        ControlKind::Radio => unreachable!("a radio is a column of radios or a pop-up"),
        // Knob and box share one range and a step of one.
        ControlKind::Slider => (
            NodeKind::Number,
            match (whole_value(&control.value), slider_bounds(&control.id)) {
                (Some((value, draft)), Some((low, high))) => NodeState::Number(NumberState {
                    value,
                    low,
                    high,
                    step: if ControlId::parse(&control.id) == Some(ControlId::HudDuration) {
                        100
                    } else {
                        1
                    },
                    draft,
                }),
                _ => NodeState::None,
            },
        ),
        ControlKind::TextEntry => (NodeKind::Entry, NodeState::Text(control.value.clone())),
        ControlKind::Color => (NodeKind::Color, NodeState::Text(control.value.clone())),
        ControlKind::Table => (NodeKind::Table, NodeState::None),
        ControlKind::Action => (NodeKind::Button, NodeState::None),
        ControlKind::Note => unreachable!("a note has no row"),
    };
    let mut node = TreeNode::new(id.clone(), kind)
        .with_text(button_text(control, &title))
        .with_enabled(control.enabled)
        .with_disabled_reason(control.disabled_reason.clone())
        .with_state(state)
        .with_options(control.choices.iter().cloned(), control.chosen);
    if control.id == ControlId::CheckNewVersion.id()
        && control.description_id == Some(tessera_i18n::ids::UI_NEW_VERSION_AVAILABLE)
    {
        use crate::toolkit::layout::{Axis, Compact};
        let notes = TreeNode::new(id.keyed("release", "notes"), NodeKind::Button)
            .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_NEW_VERSION_NOTES));
        node = TreeNode::new(id.child("version-actions"), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                wrap: true,
                compact: Compact::Stack,
                gap: Some(Spacing::Related),
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_children([notes, node]);
    }
    if ControlId::parse(&control.id) == Some(ControlId::TestNotification) {
        node = node.with_symbol(Symbol::Notice);
    }
    // A colour is a small swatch at the end of its row, not a field that fills it.
    if kind == NodeKind::Color {
        node.layout.size = SizeRule::Metric(Measure::SwatchWidth);
    }
    if ControlId::parse(&control.id) == Some(ControlId::ResizeInterval) {
        node.layout.size = SizeRule::Metric(Measure::NumberBoxWidth);
        node.layout.text_align = Align::End;
        node.layout.text_align_compact = Align::End;
    }
    // A number that shows a unit names it, so a screen reader reads the unit with the value.
    if kind == NodeKind::Number
        && let Some(unit) = control.unit_message
    {
        node = node.with_accessible_name(
            TextRef::new(tessera_i18n::ids::UI_CAPTION_WITH_UNIT)
                .arg("label", TextArg::Text(title))
                .arg("unit", TextArg::Text(TextRef::new(unit))),
        );
    }
    node
}

/// One [`NodeKind::Choice`] listing the options of `control`, the one it shows selected. When
/// an option has a help line the pop-up sits in a group; while the option shown has one, a
/// [`NodeKind::Note`] under the pop-up, [`Spacing::Tight`], holds it, and an option with no
/// help has no note, as a radio with none has none. The ids never change, so a new choice
/// updates the pop-up and that note in place.
fn popup(id: &NodeId, control: &SectionControlDescriptor, title: TextRef) -> TreeNode {
    let id = id.clone();
    let options = control.options.iter().map(|option| ChoiceOption {
        key: option.label_id.as_str().to_owned(),
        text: TextRef::new(option.label_id),
        accessible_name: None,
    });
    let selected = control
        .options
        .iter()
        .position(|option| option.label == control.value);
    let choice = |id: NodeId| {
        TreeNode::new(id, NodeKind::Choice)
            .with_text(title.clone())
            .with_options(options, selected)
            .with_enabled(control.enabled)
            .with_disabled_reason(control.disabled_reason.clone())
    };
    if control
        .options
        .iter()
        .all(|option| option.description_id.is_none())
    {
        return choice(id);
    }
    let help = selected
        .and_then(|at| control.options[at].description_text())
        .map(|help| {
            TreeNode::new(id.child("help"), NodeKind::Note)
                .with_text(help)
                .with_look(Look::Help)
        });
    // The row shows the title and the pop-up names itself with it: the group says it no more.
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_enabled(control.enabled)
        .with_disabled_reason(control.disabled_reason.clone())
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(choice(id.child("popup")))
        .with_children(help)
}

/// One column of radios under the title of its row, [`Spacing::OptionColumn`] apart; the title is
/// the first line of the group, as the legend is the first line of its fieldset, so
/// the gap of the group separates it from the first option. Each radio and the line that
/// explains it are [`Spacing::Caption`] apart: the help follows its label flush. The column fills the value
/// area of its row, so a help line wraps on that width and not on the width of its radio.
fn radios(id: &NodeId, control: &SectionControlDescriptor, title: TextRef) -> TreeNode {
    let options = control.options.iter().map(|option| {
        let id = id.keyed("option", option.label_id.as_str());
        let help = option.description_text().map(|help| {
            TreeNode::new(id.child("help"), NodeKind::Note)
                .with_text(help)
                .with_look(Look::Help)
                // `.check small` sits under the label, past the round control.
                .with_layout(LayoutSpec {
                    note_inset: Some(Measure::RadioTitleInset),
                    ..LayoutSpec::of(NodeKind::Note)
                })
        });
        // `.check small` follows its label flush.
        TreeNode::new(id.clone(), NodeKind::Group)
            .with_enabled(control.enabled)
            .with_layout(LayoutSpec {
                gap: Some(Spacing::Caption),
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(id.child("radio"), NodeKind::Radio)
                    .with_text(TextRef::new(option.label_id))
                    .with_enabled(control.enabled)
                    .with_disabled_reason(control.disabled_reason.clone())
                    .with_state(NodeState::Checked(option.label == control.value))
                    .with_described_by(help.as_ref().map(|help| help.id.clone())),
            )
            .with_children(help)
    });
    // The title draws as the first line of the group and never as text of the group itself: the
    // group keeps it as the name a reader hears.
    let legend = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(title.clone())
        .with_layout(LayoutSpec {
            // The title of a row: one medium line, where it stood on the row.
            weight: Weight::Medium,
            lines: std::num::NonZeroU8::new(1),
            ..LayoutSpec::of(NodeKind::Info)
        });
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_accessible_name(title)
        .with_enabled(control.enabled)
        .with_disabled_reason(control.disabled_reason.clone())
        .with_layout(LayoutSpec {
            gap: Some(Spacing::OptionColumn),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(legend)
        .with_children(options)
}
