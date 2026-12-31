// SPDX-License-Identifier: GPL-3.0-or-later
//! The match fields of the rule editor: when it applies and to which application.

use super::*;

/// The "When" group: the application, how to pick it, and which of its windows the rule means.
pub(super) fn when(
    bindings: &mut Commands,
    dialog: &NodeId,
    form: &RuleForm,
    state: &RulesState,
    view: &EditorView,
    windows: &OpenWindows,
) -> TreeNode {
    let id = dialog.child("when");
    let app = id.child("app");
    let entry_line = app_entry_line(bindings, &app, form, state, view);
    let mut when = group(
        id.clone(),
        tessera_i18n::ids::UI_RULE_EDITOR_WHEN,
        Spacing::Related,
    )
    .with_heading(HeadingLevel::Three)
    .with_child(
        node(
            id.child("label"),
            NodeKind::Info,
            tessera_i18n::ids::UI_LABEL_ASSIGNMENT_ID,
        )
        .with_layout(LayoutSpec {
            weight: Weight::Medium,
            ..LayoutSpec::of(NodeKind::Info)
        }),
    )
    .with_child(entry_line);
    if !view.editing
        && let Some(note) = windows_note(windows)
    {
        when = when
            .with_child(TreeNode::new(id.child("windows-note"), NodeKind::Note).with_text(note));
    }
    when = when.with_child(node(
        id.child("app-help"),
        NodeKind::Note,
        tessera_i18n::ids::UI_RULE_EDITOR_APP_HELP,
    ));
    with_match(bindings, when, &id, form)
}

/// What the rule matches by: a kept expression, or the match options (and the title entry).
pub(super) fn with_match(
    bindings: &mut Commands,
    when: TreeNode,
    id: &NodeId,
    form: &RuleForm,
) -> TreeNode {
    match &form.kept_pattern {
        // An expression somebody wrote is shown and kept, where the options would stand.
        Some(pattern) => {
            let regex = id.child("regex");
            let shown = regex.child("shown");
            when.with_child(
                node(
                    regex.clone(),
                    NodeKind::Group,
                    tessera_i18n::ids::UI_RULE_EDITOR_CONDITION,
                )
                .with_layout(LayoutSpec {
                    gap: Some(Spacing::Tight),
                    lead: Some(Spacing::Section),
                    weight: Weight::Medium,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    line(shown.clone())
                        .with_child(
                            TreeNode::new(shown.child("pattern"), NodeKind::Info)
                                .with_text(TextRef::verbatim(pattern))
                                .with_look(Look::Code)
                                .with_layout(LayoutSpec {
                                    text: Some(Text::Mono),
                                    ..LayoutSpec::of(NodeKind::Info)
                                }),
                        )
                        .with_child(
                            node(
                                shown.child("tag"),
                                NodeKind::Info,
                                tessera_i18n::ids::UI_RULES_REGEX_TAG,
                            )
                            .with_look(Look::Tag(TagTone::Muted)),
                        ),
                )
                .with_child(node(
                    regex.child("note"),
                    NodeKind::Note,
                    tessera_i18n::ids::UI_RULE_EDITOR_REGEX_NOTE,
                )),
            )
        }
        None => {
            let matches = id.child("match");
            // The group is a `Section` apart from what comes before it.
            let mut when = when.with_child(
                node(
                    matches.clone(),
                    NodeKind::Group,
                    tessera_i18n::ids::UI_RULE_EDITOR_MATCH_LABEL,
                )
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    gap: Some(Spacing::InlineOption),
                    line_gap: Some(Spacing::InlineOptionLine),
                    lead: Some(Spacing::Section),
                    wrap: true,
                    compact: crate::toolkit::layout::Compact::Wrap,
                    weight: Weight::Medium,
                    title_inset: None,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(MATCHES.iter().map(|(kind, key, text)| {
                    command(
                        bindings,
                        Message::Field(Field::Match(*kind)),
                        matches.keyed("option", *key),
                        NodeKind::Radio,
                        *text,
                    )
                    .with_state(NodeState::Checked(form.match_by == *kind))
                })),
            );
            if form.by_title() {
                let title = id.child("title");
                when = when.with_child(with_help(
                    title.clone(),
                    command(
                        bindings,
                        Message::Field(Field::Title),
                        title.child("entry"),
                        NodeKind::TextField,
                        tessera_i18n::ids::UI_RULES_EDIT_TITLE,
                    )
                    .with_state(NodeState::Text(form.title.clone())),
                    TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_TITLE_HINT),
                ));
            }
            when
        }
    }
}

/// The application entry, the open-window picker and the button that picks by a click.
pub(super) fn app_entry_line(
    bindings: &mut Commands,
    app: &NodeId,
    form: &RuleForm,
    state: &RulesState,
    view: &EditorView,
) -> TreeNode {
    // The label over the line names the field; the field shows the example.
    let entry_line = line(app.clone()).with_child(
        command(
            bindings,
            Message::Field(Field::App),
            app.child("entry"),
            NodeKind::TextField,
            tessera_i18n::ids::UI_RULE_EDITOR_APP_PLACEHOLDER,
        )
        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_LABEL_ASSIGNMENT_ID))
        .with_state(NodeState::Text(
            view.app_display.clone().unwrap_or_else(|| form.app.clone()),
        ))
        // The field is as wide as a field reads an application in (`.app-line input`).
        .with_layout(LayoutSpec {
            size: SizeRule::AtLeast(Measure::EntryMinWidth),
            ..LayoutSpec::of(NodeKind::TextField)
        }),
    );
    // The button that picks a window by a click comes last on the line, where the line flows
    // onto the next when it is full.
    let pick = state.has_click_picker().then(|| {
        command(
            bindings,
            Message::Pick,
            app.child("pick"),
            NodeKind::Button,
            tessera_i18n::ids::UI_BUTTON_PICK_BY_CLICK,
        )
        .with_symbol(Symbol::Target)
    });
    let rows = state.open_window_choices();
    entry_line
        .with_child(
            command(
                bindings,
                Message::Field(Field::Window),
                app.child("windows"),
                NodeKind::Choice,
                tessera_i18n::ids::UI_RULES_DIALOG_PICK,
            )
            .with_enabled(!rows.is_empty())
            .with_layout(LayoutSpec {
                keeps_widest: false,
                ..LayoutSpec::of(NodeKind::Choice)
            })
            .with_options(
                rows.iter().map(|row| ChoiceOption {
                    key: row.app.clone(),
                    text: short_window_label(row),
                    accessible_name: Some(window_label(row)),
                }),
                None,
            ),
        )
        .with_children(pick)
}

/// Why no open window is offered, when none is.
pub(super) fn windows_note(windows: &OpenWindows) -> Option<TextRef> {
    match windows {
        OpenWindows::Listed(rows) if rows.is_empty() => {
            Some(TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_EMPTY))
        }
        OpenWindows::Listed(_) => None,
        OpenWindows::Unsupported => Some(TextRef::new(
            tessera_i18n::ids::UI_WINDOW_PICKER_UNSUPPORTED,
        )),
        OpenWindows::Failed(detail) => Some(
            TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_FAILED)
                .arg("detail", TextArg::Data(detail.clone())),
        ),
    }
}
