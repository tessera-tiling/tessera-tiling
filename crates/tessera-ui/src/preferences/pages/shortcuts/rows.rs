// SPDX-License-Identifier: GPL-3.0-or-later
//! The command rows of the Shortcuts page: texts, filter, recorder and menu.

use super::*;

/// The command `id` named by catalog id, with the number of a numbered command or the layout
/// of a layout selection; the counterpart of [`crate::preferences::command_label`].
pub(super) fn command_text(id: &str) -> TextRef {
    let text = TextRef::new(
        command_message_id(id).expect("every command of the page is named by the command catalog"),
    );
    if let Some((_, number)) = parse_indexed(id) {
        text.arg("number", TextArg::Count(i64::from(number)))
    } else if let Ok(command) = id.parse::<CustomCommand>() {
        let number = match command {
            CustomCommand::Command1 => 1,
            CustomCommand::Command2 => 2,
            CustomCommand::Command3 => 3,
            CustomCommand::Command4 => 4,
        };
        text.arg("number", TextArg::Count(i64::from(number)))
    } else if let Some(layout) = layout_selection_layout(id) {
        text.arg(
            "layout",
            TextArg::Text(TextRef::new(layout_message(layout))),
        )
    } else {
        text
    }
}

/// The text of the chip of `filter`; the Conflicts chip shows how many collisions the page
/// lists, and no number when there is none.
pub(super) fn filter_text(filter: ShortcutFilter, conflicts: usize) -> TextRef {
    match filter {
        ShortcutFilter::Primary => TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_FILTER_PRIMARY),
        ShortcutFilter::All => TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_FILTER_ALL),
        ShortcutFilter::Subject(subject) => TextRef::new(subject.title_id()),
        ShortcutFilter::Conflicts if conflicts == 0 => {
            TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_GROUP_CONFLICTS)
        }
        ShortcutFilter::Conflicts => TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_FILTER_CONFLICTS)
            .arg(
                "count",
                TextArg::Count(i64::try_from(conflicts).unwrap_or(i64::MAX)),
            ),
    }
}

#[derive(Clone, Copy)]
pub(super) struct ShortcutPageFacts {
    pub(super) filter_compact: Compact,
    pub(super) search_look: Look,
    pub(super) clear_search_button: bool,
}

pub(super) const SHORTCUT_PAGE_FACTS: ShortcutPageFacts = ShortcutPageFacts {
    filter_compact: Compact::Wrap,
    search_look: Look::Plain,
    clear_search_button: true,
};

pub(super) fn shortcut_page_facts() -> &'static ShortcutPageFacts {
    &SHORTCUT_PAGE_FACTS
}

/// The filters `rows` offer one segment each; `shown` is the one in use, or `None` while
/// searching all groups. Compact windows retain the same segmented control under the field.
pub(super) fn segments(
    bindings: &mut Bindings,
    row: &NodeId,
    rows: &[CommandShortcutRow],
    conflicts: usize,
    shown: Option<ShortcutFilter>,
    facts: &ShortcutPageFacts,
) -> TreeNode {
    let id = row.child("filters");
    let chips = shortcut_filter_choices(rows).into_iter().map(|filter| {
        bindings
            .control(
                id.keyed("chip", filter_key(filter)),
                NodeKind::Chip,
                Message::Filter(filter),
            )
            .with_text(filter_text(filter, conflicts))
            .with_state(NodeState::Checked(shown == Some(filter)))
            .with_anchor(chip_anchor(filter))
    });
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_GROUP_LABEL))
        .with_look(Look::Segmented)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Tight),
            compact: facts.filter_compact,
            wrap: true,
            // `.sc-filter`: the tabs take the line under the field in the compact window.
            span_compact: Span::Full,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(chips)
}

/// `.sc-filter`: the search field and tabs share a line; tabs wrap below when the field reaches
/// its minimum width.
pub(super) fn filter_row(
    bindings: &mut Bindings,
    page: &NodeId,
    rows: &[CommandShortcutRow],
    conflicts: usize,
    shown: Option<ShortcutFilter>,
    state: &ShortcutsState,
    facts: &ShortcutPageFacts,
) -> TreeNode {
    let id = filter_row_id(page);
    // The example is what the box shows; the name is what a reader hears, since the box has no
    // visible label.
    let search = bindings
        .control(id.child("search"), NodeKind::TextField, Message::Search)
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_SHORTCUTS_FILTER_PLACEHOLDER,
        ))
        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_FILTER))
        .with_state(NodeState::Text(state.query.clone()))
        .with_look(facts.search_look)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            min_width: Some(Measure::FilterFieldMinWidth),
            ..LayoutSpec::of(NodeKind::TextField)
        })
        .with_anchor(SEARCH_ANCHOR)
        .with_read_only();
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::OptionColumn),
            wrap: true,
            compact: Compact::Wrap,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(search)
        .with_children(
            (facts.clear_search_button && !state.query.is_empty()).then(|| {
                bindings
                    .control(id.child("clear"), NodeKind::Button, Message::Clear)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_FILTER_CLEAR))
            }),
        )
        .with_child(segments(bindings, &id, rows, conflicts, shown, facts))
}

/// Whether the shortcuts did not reach the desktop, so nothing could be checked. A collision is
/// never a banner: its row says who holds the combination and the Conflicts chip counts it.
pub(super) fn not_registered(model: &PreferencesModel) -> bool {
    model.shortcuts.registration != ShortcutRegistration::Registered
}

/// Whether the session can back the shortcut of `command`: the one rule of
/// `control_offered`. A command it cannot back keeps its row, with the recorder disabled.
pub(super) fn recorder_enabled(model: &PreferencesModel, command: &str) -> bool {
    model.general.control_offered(&command_anchor(command))
}

#[derive(Clone, Copy)]
pub(super) enum ShortcutMenuAction {
    Restore,
    Disable,
    Swap,
}

impl ShortcutMenuAction {
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Restore => "restore",
            Self::Disable => "disable",
            Self::Swap => "swap",
        }
    }

    pub(super) const fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::Restore => tessera_i18n::ids::UI_SHORTCUT_DIALOG_RESTORE,
            Self::Disable => tessera_i18n::ids::UI_SHORTCUT_DISABLE,
            Self::Swap => tessera_i18n::ids::UI_SHORTCUT_SWAP,
        }
    }
}

pub(super) fn has_internal_collision(
    rows: &[CommandShortcutRow],
    current: &CommandShortcutRow,
) -> bool {
    !current.accelerator.is_empty()
        && rows.iter().any(|other| {
            other.command != current.command && other.accelerator == current.accelerator
        })
}

/// One command: its name, who holds its combination and why the last one was refused under
/// it, and at the end one line of controls: the recorder, then the button that starts the
/// recording and the menu that restores or disables the shortcut. While the row records, the
/// button and the menu give way to the one that cancels, and the row wears the accent.
pub(super) fn command_row(
    bindings: &mut Bindings,
    list: &NodeId,
    model: &PreferencesModel,
    row: &CommandShortcutRow,
    all_rows: &[CommandShortcutRow],
    state: &ShortcutsState,
) -> TreeNode {
    let id = list.keyed("row", row.command.as_str());
    let name = command_text(&row.command);
    let enabled = recorder_enabled(model, &row.command);
    let recording = state.recording.as_deref() == Some(row.command.as_str());
    let controls_id = id.child("controls");
    let recorder = bindings
        .control(
            controls_id.child("recorder"),
            NodeKind::ShortcutRecorder,
            Message::Record(row.command.clone()),
        )
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_SHORTCUTS_RECORDING_PROMPT,
        ))
        .with_accessible_name(
            TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CHANGE_FOR)
                .arg("action", TextArg::Text(name.clone())),
        )
        .with_subject(name.clone())
        .with_state(NodeState::Text(row.accelerator.clone()))
        .with_recording(recording)
        .with_layout(LayoutSpec {
            weight: Weight::Semibold,
            text: Some(Text::Body),
            gap: Some(Spacing::Tight),
            text_align: Align::End,
            text_align_compact: Align::End,
            ..LayoutSpec::of(NodeKind::ShortcutRecorder)
        })
        .with_enabled(enabled)
        .with_anchor(command_anchor(&row.command));
    let button = |bindings: &mut Bindings,
                  message: Message,
                  key: &'static str,
                  text: tessera_i18n::Message,
                  named: tessera_i18n::Message| {
        bindings
            .control(controls_id.child(key), NodeKind::Button, message)
            .with_text(TextRef::new(text))
            .with_accessible_name(TextRef::new(named).arg("action", TextArg::Text(name.clone())))
            .with_enabled(enabled)
    };
    let more = bindings
        .control(
            controls_id.child("more"),
            NodeKind::MenuButton,
            Message::More(row.command.clone()),
        )
        .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_MORE))
        // `.sc-more`: the compact window gives "More…" a line of its own under the keys.
        .with_layout(LayoutSpec {
            span_compact: Span::Full,
            ..LayoutSpec::of(NodeKind::MenuButton)
        })
        .with_accessible_name(
            TextRef::new(tessera_i18n::ids::UI_SHORTCUT_MORE_FOR)
                .arg("action", TextArg::Text(name.clone())),
        )
        .with_enabled(enabled)
        .with_layout(LayoutSpec {
            span_compact: Span::Full,
            ..LayoutSpec::of(NodeKind::MenuButton)
        })
        .with_options(
            {
                let mut actions = vec![ShortcutMenuAction::Restore, ShortcutMenuAction::Disable];
                if has_internal_collision(all_rows, row) {
                    actions.push(ShortcutMenuAction::Swap);
                }
                actions.into_iter().map(|action| ChoiceOption {
                    key: action.key().to_owned(),
                    text: TextRef::new(action.message_id()),
                    accessible_name: None,
                })
            },
            None,
        );
    let controls = TreeNode::new(controls_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            compact: Compact::Wrap,
            min_width: None,
            title_inset: None,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(recorder)
        .with_children(if recording {
            vec![button(
                bindings,
                Message::Cancel(row.command.clone()),
                "cancel",
                tessera_i18n::ids::UI_SHORTCUT_CANCEL,
                tessera_i18n::ids::UI_SHORTCUT_CANCEL_FOR,
            )]
        } else {
            vec![
                button(
                    bindings,
                    Message::Change(row.command.clone()),
                    "change",
                    tessera_i18n::ids::UI_SHORTCUT_CHANGE,
                    tessera_i18n::ids::UI_SHORTCUT_CHANGE_FOR,
                ),
                more,
            ]
        });
    let conflict = row.conflict.as_ref().map(|owner| {
        let holder = shown_collisions(model)
            .into_iter()
            .find(|collision| collision.command == row.command)
            .map_or_else(
                || owner.clone(),
                |collision| collision_holder(&model.shortcuts, collision),
            );
        TreeNode::new(id.child("conflict"), NodeKind::Note)
            .with_level(Level::Failure)
            .with_symbol(Symbol::Level(Level::Failure))
            .with_text(
                TextRef::new(tessera_i18n::ids::UI_SHORTCUT_COLLISION_OCCUPIED)
                    .arg("owner", TextArg::Data(holder)),
            )
    });
    let internal_collision = has_internal_collision(all_rows, row).then(|| {
        let group = id.child("internal-collision");
        TreeNode::new(group.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Related),
                wrap: true,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(group.child("duplicate"), NodeKind::Note)
                    .with_level(Level::Warning)
                    .with_symbol(Symbol::Warning)
                    .with_text(TextRef::new(
                        tessera_i18n::ids::UI_SHORTCUT_COLLISION_DUPLICATE,
                    )),
            )
            .with_child(
                bindings
                    .control(
                        group.child("swap"),
                        NodeKind::Button,
                        Message::Swap(row.command.clone()),
                    )
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUT_SWAP)),
            )
    });
    let refusal_id = id.child("refusal");
    let refusal = state
        .refused
        .iter()
        .filter(|(command, _)| *command == row.command)
        .map(|(_, reason)| {
            TreeNode::new(refusal_id.clone(), NodeKind::Note)
                .with_level(Level::Failure)
                .with_live(Live::Assertive)
                .with_text(reason.clone())
        });
    TreeNode::new(id, NodeKind::ListRow)
        .with_look(Look::ShortcutRow)
        .with_layout(LayoutSpec {
            compact: Compact::Stack,
            divider: true,
            min_height: Some(Measure::RuleRowMinHeight),
            size: SizeRule::Intrinsic,
            selected_fill: Some(Tint::RECORDING_ROW_FILL),
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_state(NodeState::Checked(recording))
        .with_text(name)
        .with_children(conflict)
        .with_children(internal_collision)
        .with_children(refusal)
        .with_child(controls)
}
