// SPDX-License-Identifier: GPL-3.0-or-later
//! What the rule does and which windows it reaches.

use super::*;

/// The "Then" group: what the rule does.
pub(super) fn then(
    bindings: &mut Commands,
    dialog: &NodeId,
    form: &RuleForm,
    state: &RulesState,
) -> TreeNode {
    let id = dialog.child("then");
    let float = id.child("float");
    let mut then = group(
        id.clone(),
        tessera_i18n::ids::UI_RULE_EDITOR_THEN,
        Spacing::Related,
    )
    .with_heading(HeadingLevel::Three)
    .with_child(with_help(
        float.clone(),
        bindings
            .control(
                float.child("switch"),
                NodeKind::Switch,
                Message::Field(Field::Float),
            )
            .with_text(state.exception_text())
            .with_look(Look::CaptionedCheckbox)
            .with_state(NodeState::Checked(form.floats)),
        state.effect_help_text(),
    ));
    if state.lists_areas() {
        let area = dialog.child("then").child("area");
        // At least the area the rule names is listed, as the rule may name one no area row has.
        let areas = state.area_choices(form.area.map_or(0, |area| {
            u32::try_from(crate::preferences::labels::display_ordinal(area)).unwrap_or(u32::MAX)
        }));
        let choices = areas
            .iter()
            .skip(1)
            .zip(0u32..)
            .map(|(name, place)| ChoiceOption {
                key: place.to_string(),
                text: TextRef::new(tessera_i18n::ids::UI_RULES_BADGE_AREA)
                    .arg("area", TextArg::Data(name.clone())),
                accessible_name: None,
            });
        let choice = command(
            bindings,
            Message::Field(Field::Destination),
            area.child("choice"),
            NodeKind::Choice,
            tessera_i18n::ids::UI_RULE_EDITOR_AREA_LABEL,
        )
        // The choice is for a rule that names an area: it is off while no area is chosen.
        .with_enabled(form.area.is_some())
        .with_options(choices, form.area.map(|area| area as usize));
        then = then.with_child(
            line(area.clone())
                .with_child(
                    command(
                        bindings,
                        Message::Field(Field::Area),
                        area.child("switch"),
                        NodeKind::Switch,
                        tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_AREA,
                    )
                    .with_look(Look::CaptionedCheckbox)
                    .with_state(NodeState::Checked(form.area.is_some())),
                )
                .with_child(choice),
        );
    }
    then.with_child(
        command(
            bindings,
            Message::Field(Field::Main),
            id.child("open-in-main"),
            NodeKind::Switch,
            tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_OPEN_IN_MAIN,
        )
        .with_look(Look::CaptionedCheckbox)
        .with_state(NodeState::Checked(form.open_in_main)),
    )
    .with_child(
        command(
            bindings,
            Message::Field(Field::Sticky),
            id.child("sticky"),
            NodeKind::Switch,
            tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_STICKY,
        )
        .with_look(Look::CaptionedCheckbox)
        .with_state(NodeState::Checked(form.sticky)),
    )
    .with_child(
        command(
            bindings,
            Message::Field(Field::Fullscreen),
            id.child("open-fullscreen"),
            NodeKind::Switch,
            tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_OPEN_FULLSCREEN,
        )
        .with_look(Look::CaptionedCheckbox)
        .with_state(NodeState::Checked(form.open_fullscreen)),
    )
}

/// The open windows the rule `form` describes reaches.
pub(super) fn reached_windows(form: &RuleForm, state: &RulesState) -> Vec<OpenWindowRow> {
    let Some(rule) = crate::preferences::rule_form::rule_for(&form.app, &form.condition()) else {
        return Vec::new();
    };
    state
        .open_window_choices()
        .into_iter()
        .filter(|row| crate::preferences::rule_form::rule_matches_row(&rule, row))
        .collect()
}

/// The reach box: how many open windows the rule reaches and which.
pub(super) fn reach(
    dialog: &NodeId,
    form: &RuleForm,
    state: &RulesState,
    reached_rows: &[OpenWindowRow],
    bullet: char,
) -> TreeNode {
    let id = dialog.child("reach");
    let reached = state.reach(form);
    let windows: Vec<TreeNode> = reached_rows
        .iter()
        .take(3)
        .zip(0u32..)
        .map(|(row, place)| {
            // Each window is a list item: the mark, then its title (the app is the rule's
            // own), set in from the count.
            let title = row.title.as_deref().map_or_else(
                || TextArg::Text(TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_NO_TITLE)),
                |title| TextArg::Data(super::super::rules::short_title(title)),
            );
            TreeNode::new(id.keyed("window", place.to_string()), NodeKind::Note)
                .with_look(Look::ReachItem)
                .with_text(
                    TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_PREVIEW_ITEM)
                        .arg("marker", TextArg::Data(bullet.to_string()))
                        .arg("window", title),
                )
                .with_accessible_name(
                    TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_PREVIEW_ITEM)
                        .arg("marker", TextArg::Data(bullet.to_string()))
                        .arg("window", TextArg::Text(window_label(row))),
                )
                .with_layout(LayoutSpec {
                    lines: std::num::NonZeroU8::new(1),
                    ..LayoutSpec::of(NodeKind::Note)
                })
        })
        .collect();
    let count = if form.named() {
        TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_PREVIEW_COUNT).arg(
            "count",
            TextArg::Count(i64::try_from(reached_rows.len()).unwrap_or(i64::MAX)),
        )
    } else {
        TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_PREVIEW_PICK_APP)
    };
    // The box is padded and set in the size of text the `.reach` has; the windows
    // it lists are bulleted and indented under the count (`DrawnValues::rules`).
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_look(Look::Reach)
        .with_live(Live::Polite)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(id.child("count"), NodeKind::Info)
                .with_text(count)
                .with_layout(LayoutSpec {
                    weight: Weight::Medium,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_children(windows)
        .with_children(reached.hint.map(|_| {
            node(
                id.child("hint"),
                NodeKind::Note,
                tessera_i18n::ids::UI_RULE_EDITOR_PREVIEW_FUTURE,
            )
        }))
}
