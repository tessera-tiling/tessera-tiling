// SPDX-License-Identifier: GPL-3.0-or-later
//! The detail of the layout chosen in the gallery: its options, split and monitors.

use super::super::rows::{LINE_ROW, limit_line};
use super::*;

/// The card of the layout shown, as the `.detail`: its preview with the stepper of
/// the sample windows under it, its name with the tag that says where it is in use, what it
/// does, the button that puts it in use while it is not, the main pane, and the line of
/// buttons that move it or take it out of the cycle. `step`, the card of the resize step,
/// ends the controls of the main pane.
pub(super) fn detail(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
    step: Option<TreeNode>,
) -> TreeNode {
    let id = detail_id(page);
    let layout = state.shown();
    let name = TextRef::new(layout_message(layout));
    let place = state.shown_position();
    let length = state.cycle().len();
    // `.prev-bar` is a row of the card: its label at the start, the stepper at the end. The
    // row keeps the leading label from being read as the caption of a control inside a card.
    let samples = NumberState {
        value: state.sample_windows(),
        low: SAMPLE_WINDOWS_MIN,
        high: SAMPLE_WINDOWS_MAX,
        step: 1,
        draft: None,
    };
    let limit = limit_line(id.child("sample-windows-limit"), &samples);
    let sample = bindings
        .control(sample_id(page), NodeKind::Number, Message::Sample)
        .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_SAMPLE_WINDOWS))
        .with_stepper()
        .with_look(Look::Muted)
        // `.prev-bar span`: just under the body (`.93em`).
        .with_layout(LayoutSpec {
            text: Some(Text::Note),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Number)
        })
        .with_state(NodeState::Number(samples))
        .with_described_by(limit.as_ref().map(|line| line.id.clone()));
    let stepper = TreeNode::new(sample_row_id(page), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(sample);
    let heading_id = head_id(page).child("heading");
    let tag = state.badge_text().map(|text| {
        TreeNode::new(heading_id.child("badge"), NodeKind::Info)
            .with_text(text)
            .with_look(Look::Tag(TagTone::Brand))
            // The pill of the title is drawn at the share of the title's own size (`.tag` in
            // `.detail h3`), not of the body's.
            .with_layout(LayoutSpec {
                text: Some(Text::CardTitle),
                ..LayoutSpec::of(NodeKind::Info)
            })
    });
    let heading = TreeNode::new(heading_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            wrap: true,
            // `.detail h3`: a wrapping flex row with gap 8: the tag stands beside the name, and
            // under it, 8 below, when the line is full.
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(heading_id.child("title"), NodeKind::Info)
                .with_text(name.clone())
                .with_heading(HeadingLevel::Three)
                .with_layout(LayoutSpec {
                    text: Some(Text::CardTitle),
                    weight: Weight::Heading,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_children(tag);
    // The button is as wide as its words: a line of its own that holds it keeps it from
    // stretching across the card.
    let use_button = (!state.shown_is_active()).then(|| {
        TreeNode::new(use_row_id(page), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Start,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                bindings
                    .control(use_id(page), NodeKind::Button, Message::Use)
                    .with_text(
                        TextRef::new(tessera_i18n::ids::UI_LAYOUTS_USE_IN)
                            .arg("place", use_place(model)),
                    )
                    .with_prominent(),
            )
    });
    let head = TreeNode::new(head_id(page), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(heading)
        .with_child(
            TreeNode::new(head_id(page).child("description"), NodeKind::Note)
                .with_text(TextRef::new(layout_entry(layout).description))
                .with_look(Look::Help)
                // `.detail p`: just under the body (`.93em`), not the caption.
                .with_layout(LayoutSpec {
                    text: Some(Text::Note),
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_children(use_button);
    let knobs = TreeNode::new(knobs_id(page), NodeKind::Group)
        .with_look(Look::Knobs)
        .with_layout(LayoutSpec {
            divider: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(main_pane(bindings, &knobs_id(page), layout, model))
        .with_children(step);
    // The button shows a short label; the sentence is what a reader speaks.
    let button = |bindings: &mut Bindings,
                  node: NodeId,
                  label: tessera_i18n::Message,
                  sentence: tessera_i18n::Message,
                  enabled: bool,
                  symbol| {
        bindings
            .control(node, NodeKind::Button, Message::Remove)
            .with_text(TextRef::new(label))
            .with_accessible_name(TextRef::new(sentence).arg("name", TextArg::Text(name.clone())))
            .with_symbol(symbol)
            .with_look(Look::Borderless)
            .with_enabled(enabled)
    };
    let tools = TreeNode::new(actions_id(page).child("tools"), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: None,
            size: SizeRule::Fill,
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(move_menu(bindings, page, &name, place, length));
    // The last layout of the cycle stays: a cycle with no layout steps through nothing.
    let actions = TreeNode::new(actions_id(page), NodeKind::Group)
        .with_look(Look::Actions)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Tight),
            divider: true,
            // `justify-content: flex-end`: the tools part takes the room, so Remove ends the
            // row; a narrow window wraps it onto its own line.
            compact: Compact::Wrap,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(tools)
        .with_child(button(
            bindings,
            remove_id(page),
            tessera_i18n::ids::UI_INTEGRATION_CONFIRM_REMOVE,
            tessera_i18n::ids::UI_LABEL_REMOVE_LAYOUT,
            place.is_some() && length > 1,
            Symbol::Remove,
        ));
    // `.detail`: its padding and gap are the page's drawn values, the same in every library.
    TreeNode::new(id, NodeKind::Card)
        .with_text(name)
        .with_look(Look::Detail)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(previews::sample_preview(
            &id_of(page),
            layout.key(),
            layout,
            &model.drawn,
            Some(previews::layout_spacing_of(model)),
            state.sample_windows(),
            Some(gallery::main_pane_of(layout, model).layout_options()),
        ))
        .with_child(stepper)
        .with_children(limit)
        .with_child(head)
        .with_child(knobs)
        .with_child(actions)
}

/// The top of the page: the column of the cycle and the card of the layout shown beside it,
/// side by side with the gap of a float and stacked, the card under the cycle, in the compact
/// form. The columns are as tall as the taller of the two. `step` goes to the card.
pub(super) fn split(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
    step: Option<TreeNode>,
) -> TreeNode {
    TreeNode::new(split_id(page), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Stretch,
            gap: Some(Spacing::Float),
            compact: Compact::Stack,
            // The columns stand a heading gap under the title; the cards in them keep no margin.
            flush: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(cycle(bindings, page, state, model))
        .with_child(
            TreeNode::new(shown_id(page), NodeKind::Group)
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    gap: Some(Spacing::Related),
                    flush: true,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(reorder_hint(page, model))
                .with_child(detail(bindings, page, state, model, step)),
        )
}

/// The card that holds the two switches of "Where to use", under the group `where`.
pub(super) fn form_id(parent: &NodeId) -> NodeId {
    parent.child("form")
}

/// One switch of "Where to use", as any page row holds one: the row carries the id of the
/// control it changes, the line under it says what the switch does.
pub(super) fn switch_row(
    parent: &NodeId,
    control: ControlId,
    help: tessera_i18n::Message,
    on: bool,
) -> TreeNode {
    let row = parent.keyed("row", control.id());
    let title = TextRef::new(control.label_id());
    TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(title.clone())
        .with_layout(LayoutSpec {
            divider: true,
            ..LINE_ROW
        })
        .with_child(
            TreeNode::new(row.child("description"), NodeKind::Note)
                .with_text(TextRef::new(help))
                .with_look(Look::Help)
                // The second line of the row: in the narrow form its text starts under the
                // switch's label.
                .with_layout(LayoutSpec {
                    pad: Some(Spacing::CompactIndent),
                    compact: Compact::Indent,
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_child(
            TreeNode::new(row.child("control"), NodeKind::Switch)
                .with_text(title)
                .with_state(NodeState::Checked(on))
                .with_anchor(control.id())
                .with_described_by([row.child("description")]),
        )
}

/// The menu that moves the layout shown to the start, one place earlier or later, or to the
/// end of the cycle; it offers only the moves that change its place.
fn move_menu(
    bindings: &mut Bindings,
    page: &NodeId,
    name: &TextRef,
    place: Option<usize>,
    length: usize,
) -> TreeNode {
    let offered = place.map_or_else(Vec::new, |from| CycleMove::offered(from, length));
    bindings
        .control(move_id(page), NodeKind::MenuButton, Message::Move)
        .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_MOVE))
        .with_accessible_name(
            TextRef::new(tessera_i18n::ids::UI_LABEL_MOVE_LAYOUT)
                .arg("name", TextArg::Text(name.clone())),
        )
        .with_look(Look::Borderless)
        .with_enabled(!offered.is_empty())
        .with_options(
            offered.into_iter().map(|(step, _)| ChoiceOption {
                key: step.key().to_owned(),
                text: TextRef::new(step.message()),
                accessible_name: None,
            }),
            None,
        )
}

#[test]
fn switch_description_starts_at_the_title_edge() {
    use crate::toolkit::{drawn::DrawnValues, id::Surface, layout::container_form};
    let row = switch_row(
        &NodeId::root(Surface::Preferences),
        ControlId::Arrangement,
        tessera_i18n::ids::UI_TOOLTIP_INDEPENDENT_PER_OUTPUT,
        false,
    );
    let note = &row.children[0];
    for compact in [true, false] {
        let hint = container_form(&note.layout, note.look, compact, &DrawnValues::DEFAULT);
        tessera_ui_test_support::assert_eq!(hint.pad, None);
    }
}
