// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule tester: the verdict for the tested window.

use super::*;

/// The two lines of a verdict on one window: what happens, why, and where it opens.
pub(super) fn verdict(
    bindings: &mut Commands,
    state: &RulesState,
    model: &PreferencesModel,
    id: &NodeId,
    window: &OpenWindowRow,
) -> TreeNode {
    let verdict = state.verdict(window, state.window_is_small(window));
    let rule_of = |rows: Vec<RuleRow>, place: usize| {
        rows.get(place)
            .map(|row| state.rule_label(row))
            .unwrap_or_default()
    };
    let cause = match verdict.cause {
        FloatCause::Rule(place) => TextRef::new(tessera_i18n::ids::UI_RULES_CAUSE_RULE).arg(
            "rule",
            TextArg::Data(rule_of(state.exception_rows(), place)),
        ),
        FloatCause::SmallWindow => TextRef::new(tessera_i18n::ids::UI_RULES_CAUSE_SMALL)
            .arg(
                "size",
                TextArg::Count(i64::from(model.floating.small_window_threshold)),
            )
            .arg(
                "unit",
                TextArg::Text(TextRef::new(length_unit_message_on(model.general.terms))),
            ),
        FloatCause::Default => TextRef::new(tessera_i18n::ids::UI_RULES_CAUSE_DEFAULT),
    };
    let what = if verdict.floats {
        tessera_i18n::ids::UI_RULES_VERDICT_FLOAT
    } else {
        tessera_i18n::ids::UI_RULES_VERDICT_TILE
    };
    let mut lines = vec![(TextRef::new(what), cause)];
    let workspace = verdict
        .destination
        .as_ref()
        .and_then(|(destination, place)| match destination.workspace {
            tessera_core::rules::DestinationWorkspace::Named(workspace) => {
                Some((workspace.raw(), *place))
            }
            tessera_core::rules::DestinationWorkspace::Current => None,
        });
    if state.lists_areas() {
        lines.push(match workspace {
            Some((area, place)) => (
                TextRef::new(tessera_i18n::ids::UI_RULES_VERDICT_AREA_OPEN)
                    .arg("area", TextArg::Data(state.area_name(area))),
                TextRef::new(tessera_i18n::ids::UI_RULES_CAUSE_AREA_RULE)
                    .arg(
                        "position",
                        TextArg::Count(crate::preferences::labels::display_ordinal(place)),
                    )
                    .arg("rule", TextArg::Data(rule_of(state.area_rows(), place))),
            ),
            None => (
                TextRef::new(tessera_i18n::ids::UI_RULES_VERDICT_AREA_CURRENT),
                TextRef::new(tessera_i18n::ids::UI_RULES_CAUSE_AREA_NONE),
            ),
        });
    }
    let verdict_id = id.child("verdict");
    let lines_id = verdict_id.child("lines");
    // A live region says its own name: without one a reader hears nothing of the result.
    let spoken = TextRef::lines(
        lines
            .iter()
            .flat_map(|(what, why)| [what.clone(), why.clone()]),
    );
    let winning_rule = match (workspace, verdict.cause) {
        (Some((area, place)), _) => Some((
            rule_of(state.area_rows(), place),
            TextRef::new(tessera_i18n::ids::UI_RULES_VERDICT_AREA_OPEN)
                .arg("area", TextArg::Data(state.area_name(area))),
        )),
        (None, FloatCause::Rule(place)) => Some((
            rule_of(state.exception_rows(), place),
            TextRef::new(if verdict.floats {
                tessera_i18n::ids::UI_RULES_VERDICT_FLOAT
            } else {
                tessera_i18n::ids::UI_RULES_VERDICT_TILE
            }),
        )),
        _ => None,
    };
    let chain = winning_rule.as_ref().map(|(rule_name, outcome)| {
        let win_name = state.app_display_name(&window.app);
        TreeNode::new(lines_id.child("chain"), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Tight),
                wrap: true,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(lines_id.child("chain").child("trail"), NodeKind::Info).with_text(
                    TextRef::new(tessera_i18n::ids::UI_RULES_VERDICT_CHAIN)
                        .arg("window", TextArg::Data(win_name))
                        .arg("rule", TextArg::Data(rule_name.clone()))
                        .arg("outcome", TextArg::Text(outcome.clone())),
                ),
            )
            .with_child(
                bindings
                    .control(
                        lines_id.child("chain").child("edit-rule"),
                        NodeKind::Button,
                        Message::Verdict,
                    )
                    .with_text(TextRef::new(tessera_i18n::ids::UI_RULES_VERDICT_EDIT)),
            )
    });
    // The box states a result: the glyph of the target, then a line for each thing it says.
    TreeNode::new(verdict_id.clone(), NodeKind::Group)
        .with_look(Look::Verdict)
        .with_level(Level::Success)
        .with_role(Role::Status)
        .with_live(Live::Polite)
        .with_accessible_name(spoken)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Start,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(verdict_id.child("glyph"), NodeKind::Diagram)
                .with_symbol(Symbol::Target)
                .with_symbol_ink(SymbolInk::Brand)
                .with_decorative(true),
        )
        .with_child(
            TreeNode::new(lines_id.clone(), NodeKind::Group)
                .with_look(Look::VerdictLines)
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    align: Align::Start,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(chain)
                .with_children(lines.into_iter().enumerate().map(|(place, (what, why))| {
                    let line = lines_id.keyed("line", place.to_string());
                    // One line of text: what happens, then why, which wraps in what the line
                    // leaves, not on a line of its own.
                    TreeNode::new(line.clone(), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            axis: Axis::Horizontal,
                            align: Align::Start,
                            gap: Some(Spacing::Tight),
                            size: SizeRule::Fill,
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_look(Look::VerdictLine)
                        .with_child(
                            TreeNode::new(line.child("what"), NodeKind::Info)
                                .with_text(what)
                                .with_layout(LayoutSpec {
                                    weight: Weight::Semibold,
                                    ..LayoutSpec::of(NodeKind::Info)
                                }),
                        )
                        .with_child(
                            TreeNode::new(line.child("why"), NodeKind::Note)
                                .with_text(why)
                                // The `small` beside the verdict's words, in the text ink: the
                                // secondary ink reads under 4.5:1 on an accent-soft fill.
                                .with_layout(LayoutSpec {
                                    text: Some(Text::Hint),
                                    ink: Some(Color::Text),
                                    size: SizeRule::Fill,
                                    ..LayoutSpec::of(NodeKind::Note)
                                }),
                        )
                })),
        )
}

/// The test of the rules on an open window (`.tester`): its label, the window offered and the
/// verdict on the one the reader picked (`tested`, the first until then).
pub(super) fn test(
    bindings: &mut Commands,
    state: &RulesState,
    model: &PreferencesModel,
    page: &NodeId,
    tested: Option<usize>,
) -> TreeNode {
    let id = page.child("test");
    let windows: Vec<OpenWindowRow> = match state.open_windows() {
        OpenWindows::Listed(rows) => rows.into_iter().filter(|row| !row.app.is_empty()).collect(),
        _ => Vec::new(),
    };
    let selected = tested.unwrap_or(0).min(windows.len().saturating_sub(1));
    let label = node(
        id.child("label"),
        NodeKind::Info,
        tessera_i18n::ids::UI_RULES_TEST_LABEL,
    )
    .with_look(Look::TesterTitle)
    .with_layout(LayoutSpec {
        weight: Weight::Semibold,
        ..LayoutSpec::of(NodeKind::Info)
    });
    // The label above draws the legend; the choice keeps it as its name for assistive technology.
    let choice = bindings
        .control(id.child("window"), NodeKind::Choice, Message::Test)
        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_RULES_TEST_LABEL))
        .with_layout(LayoutSpec {
            span: Span::Full,
            lines: std::num::NonZeroU8::new(1),
            ..LayoutSpec::of(NodeKind::Choice)
        })
        .with_options(
            windows
                .iter()
                .map(|row| crate::toolkit::component::ChoiceOption {
                    key: row.app.clone(),
                    text: short_window_label(row),
                    accessible_name: Some(window_label(row)),
                }),
            (!windows.is_empty()).then_some(selected),
        );
    let test = TreeNode::new(id.clone(), NodeKind::Card)
        .with_look(Look::Tester)
        .with_layout(LayoutSpec {
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(label)
        .with_child(choice);
    match windows.get(selected) {
        Some(window) => test.with_child(verdict(bindings, state, model, &id, window)),
        None => test.with_child(node(
            id.child("none"),
            NodeKind::Note,
            tessera_i18n::ids::UI_RULES_TEST_NONE,
        )),
    }
}
