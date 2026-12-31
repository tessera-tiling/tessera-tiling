// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the Rules page: window labels, flows and the controls of a rule.

use super::super::rows::row_help;
use super::*;

/// How a list names an open window: its application and title, or that it has no title.
pub(in crate::preferences::pages) fn window_label(row: &OpenWindowRow) -> TextRef {
    let title = row.title.as_ref().map_or_else(
        || TextArg::Text(TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_NO_TITLE)),
        |title| TextArg::Data(safe_title(title)),
    );
    TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_CANDIDATE)
        .arg("app", TextArg::Data(row.known_name().to_owned()))
        .arg("title", title)
}

pub(in crate::preferences::pages) fn short_window_label(row: &OpenWindowRow) -> TextRef {
    let mut short = row.clone();
    short.title = row.title.as_deref().map(short_title);
    window_label(&short)
}

pub(super) fn node(id: NodeId, kind: NodeKind, text: tessera_i18n::Message) -> TreeNode {
    TreeNode::new(id, kind).with_text(TextRef::new(text))
}

pub(super) fn group(id: NodeId, text: tessera_i18n::Message) -> TreeNode {
    node(id, NodeKind::Group, text).with_layout(LayoutSpec {
        gap: Some(Spacing::Related),
        ..LayoutSpec::of(NodeKind::Group)
    })
}

/// A line of parts that flow onto the next line when they do not fit.
pub(super) fn flow(id: NodeId, gap: Spacing) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        axis: Axis::Horizontal,
        align: Align::Center,
        gap: Some(gap),
        wrap: true,
        ..LayoutSpec::of(NodeKind::Group)
    })
}

/// A text that stands on its own, not a sentence a catalog holds: a name, a number, an arrow.
pub(super) fn verbatim(id: NodeId, kind: NodeKind, text: impl Into<String>) -> TreeNode {
    TreeNode::new(id, kind).with_text(TextRef::verbatim(text.into()))
}

/// The key of a row: the source that holds the rule and the place of its title there.
pub(super) fn row_key(rows: &[RuleRow], place: usize) -> String {
    let source = rows[place].source;
    let title = rows[..place]
        .iter()
        .filter(|row| row.source == source)
        .count();
    format!("{}#{title}", source.enabled_control_id())
}

/// What a rule says: the application, the windows it reaches, a pill when the condition was
/// written by hand, an arrow and what the rule does (`.copy`), then `unmoved`, the lines that say
/// why it does not move. A rule that is off is faded.
pub(super) fn copy(
    state: &RulesState,
    id: &NodeId,
    row: &RuleRow,
    order: Option<usize>,
    unmoved: Vec<TreeNode>,
) -> TreeNode {
    let parts = state.row_parts(row);
    let mut short_row = row.clone();
    short_row.condition = match &row.condition {
        RuleCondition::TitleContains(title) => RuleCondition::TitleContains(short_title(title)),
        RuleCondition::TitleExact(title) => RuleCondition::TitleExact(short_title(title)),
        RuleCondition::Regex(pattern) => RuleCondition::Regex(short_title(pattern)),
        RuleCondition::App => RuleCondition::App,
    };
    let short_parts = state.row_parts(&short_row);
    let copy = id.child("copy");
    let words = copy.child("words");
    let when = words.child("when");
    // The gap between its parts is `DrawnValues::rules.when_gap` (a word space, not a control gap).
    let mut condition = flow(when.clone(), Spacing::Tight).with_child(
        verbatim(when.child("app"), NodeKind::Info, parts.app).with_layout(LayoutSpec {
            // `<strong>` beside the muted `small`: the ink of the text, not of the hint.
            ink: Some(Color::Text),
            weight: Weight::Semibold,
            ..LayoutSpec::of(NodeKind::Info)
        }),
    );
    condition = match &row.condition {
        // An expression is drawn apart, as code, between the words that introduce it.
        RuleCondition::Regex(pattern) => {
            let (before, after) = state.regex_runs();
            condition
                .with_child(
                    // `small` beside the words: the hint of the scale, not the caption.
                    verbatim(when.child("before"), NodeKind::Note, before).with_layout(
                        LayoutSpec {
                            text: Some(Text::Hint),
                            ..LayoutSpec::of(NodeKind::Note)
                        },
                    ),
                )
                .with_child(
                    verbatim(when.child("pattern"), NodeKind::Info, short_title(pattern))
                        .with_accessible_name(TextRef::verbatim(safe_title(pattern)))
                        .with_look(Look::Code)
                        .with_layout(LayoutSpec {
                            text: Some(Text::Mono),
                            lines: std::num::NonZeroU8::new(1),
                            ..LayoutSpec::of(NodeKind::Info)
                        }),
                )
                .with_children((!after.is_empty()).then(|| {
                    verbatim(when.child("after"), NodeKind::Note, after).with_layout(LayoutSpec {
                        text: Some(Text::Hint),
                        ..LayoutSpec::of(NodeKind::Note)
                    })
                }))
        }
        _ => condition.with_child(
            verbatim(
                when.child("condition"),
                NodeKind::Note,
                short_parts.condition,
            )
            .with_accessible_name(TextRef::verbatim(parts.condition))
            .with_layout(LayoutSpec {
                text: Some(Text::Hint),
                lines: std::num::NonZeroU8::new(1),
                ..LayoutSpec::of(NodeKind::Note)
            }),
        ),
    };
    // `.rule-row`: the icon stays centred beside the words (`.copy { flex: 1; flex-wrap:
    // wrap }`), which take the rest of the line and flow under their own start.
    TreeNode::new(copy.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::RowPadH),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_dimmed(!row.enabled)
        .with_children(order.map(|place| {
            let grip = copy.child("grip");
            TreeNode::new(grip.clone(), NodeKind::Diagram)
                .with_symbol(Symbol::Grip)
                .with_decorative(true)
                .with_child(
                    verbatim(
                        grip.child("place"),
                        NodeKind::Info,
                        crate::preferences::labels::display_ordinal(place).to_string(),
                    )
                    .with_layout(LayoutSpec {
                        // `.rule-row .ord { font-weight: 600 }`.
                        weight: Weight::Semibold,
                        ..LayoutSpec::of(NodeKind::Info)
                    })
                    .with_decorative(true),
                )
        }))
        // Keyed by its application: a row that now names another one (the next rule after a
        // removal) gets a new icon, not the old picture with a new name.
        .with_child(
            TreeNode::new(copy.keyed("icon", row.app.clone()), NodeKind::Diagram)
                .with_text(TextRef::verbatim(&row.app))
                .with_symbol(Symbol::Application(AppGlyph::of([row.app.as_str()])))
                .with_decorative(true),
        )
        .with_child(
            TreeNode::new(words.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::Tight),
                    wrap: true,
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(condition)
                .with_children(parts.regex_tag.map(|_| {
                    TreeNode::new(words.child("tag"), NodeKind::Diagram)
                        .with_symbol(Symbol::Regex)
                        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_RULES_REGEX_TAG))
                }))
                .with_child(
                    verbatim(words.child("arrow"), NodeKind::Info, "→").with_decorative(true),
                )
                .with_child(
                    verbatim(words.child("effect"), NodeKind::Info, parts.effect)
                        .with_look(Look::Effect)
                        .with_layout(LayoutSpec {
                            // `.fx { font-weight: 500 }`, as `DrawnValues::rules.effect`.
                            weight: Weight::Medium,
                            ..LayoutSpec::of(NodeKind::Info)
                        }),
                )
                .with_children(unmoved),
        )
}

/// Why the area rule at `index` does not move that way, with the key of the line that says it: it
/// is the only one, the same both ways, or already the first, or the last. `None` while it moves.
pub(super) fn unmoved_reason(
    state: &RulesState,
    index: usize,
    earlier: bool,
) -> Option<(&'static str, tessera_i18n::Message)> {
    if state.can_move_area_rule(index, earlier) {
        return None;
    }
    Some(if !state.can_move_area_rule(index, !earlier) {
        ("only", tessera_i18n::ids::UI_RULES_ONLY_RULE)
    } else if earlier {
        ("first", tessera_i18n::ids::UI_RULES_ALREADY_FIRST)
    } else {
        ("last", tessera_i18n::ids::UI_RULES_ALREADY_LAST)
    })
}

/// The line of the area rule `row` that says why it does not move that way.
fn unmoved(state: &RulesState, id: &NodeId, row: &RuleRow, earlier: bool) -> Option<TreeNode> {
    let (key, message) = unmoved_reason(state, state.area_index(row)?, earlier)?;
    let words = id.child("copy").child("words");
    Some(row_help(words.child(key), TextRef::new(message)))
}

/// The controls at the end of a row: the two moves of an area rule, the switch that turns the
/// rule on or off, and the buttons that edit it and remove it. They go onto a line of their
/// own, under what the rule says, in the compact form.
pub(super) fn controls(
    bindings: &mut Commands,
    place: usize,
    state: &RulesState,
    id: &NodeId,
    row: &RuleRow,
    orderable: bool,
) -> TreeNode {
    let controls = id.child("controls");
    let named = |text: tessera_i18n::Message| {
        TextRef::new(text).arg("app", TextArg::Data(state.app_display_name(&row.app)))
    };
    // An icon button carries no text: its name is the sentence a reader speaks. It draws no
    // bezel, its symbol alone (`.btn.icon.flat`).
    let button =
        |bindings: &mut Commands, action, key: &'static str, symbol: Symbol, sentence: TextRef| {
            bindings
                .control(
                    controls.child(key),
                    NodeKind::Button,
                    Message::Rule(place, action),
                )
                .with_symbol(symbol)
                .with_look(Look::Borderless)
                .with_accessible_name(sentence)
        };
    let mut group = TreeNode::new(controls.clone(), NodeKind::Group).with_layout(LayoutSpec {
        axis: Axis::Horizontal,
        align: Align::Center,
        gap: Some(Spacing::Tight),
        // In the compact form only, past the icon and the gap at the start, so the controls
        // stand under the words; the wide form keeps them on the line with no padding.
        pad: Some(Spacing::CompactIndent),
        compact: Compact::Indent,
        span_compact: Span::Full,
        ..LayoutSpec::of(NodeKind::Group)
    });
    if orderable {
        for (key, symbol, sentence, earlier) in [
            (
                "move-earlier",
                Symbol::MoveEarlier,
                tessera_i18n::ids::UI_RULES_MOVE_EARLIER,
                true,
            ),
            (
                "move-later",
                Symbol::MoveLater,
                tessera_i18n::ids::UI_RULES_MOVE_LATER,
                false,
            ),
        ] {
            let sentence =
                TextRef::new(sentence).arg("rule", TextArg::Data(state.row_sentence(row)));
            let unmoved = unmoved(state, id, row, earlier);
            group = group.with_child(
                button(bindings, RuleAction::Move(earlier), key, symbol, sentence)
                    .with_enabled(unmoved.is_none())
                    .with_disabled_reason(unmoved.as_ref().and_then(|line| line.text.clone()))
                    .with_described_by(unmoved.map(|line| line.id)),
            );
        }
    }
    // No row titles the switch, and the row already says the rule: it shows no caption.
    group = group.with_child(
        bindings
            .control(
                controls.child("enabled"),
                NodeKind::Switch,
                Message::Rule(place, RuleAction::Enabled),
            )
            .with_accessible_name(named(if row.enabled {
                tessera_i18n::ids::UI_RULES_ENABLED_FOR
            } else {
                tessera_i18n::ids::UI_RULES_DISABLED_FOR
            }))
            .with_state(NodeState::Checked(row.enabled)),
    );
    group
        .with_child(button(
            bindings,
            RuleAction::Edit,
            "edit",
            Symbol::Edit,
            named(tessera_i18n::ids::UI_RULES_EDIT_FOR),
        ))
        .with_child(button(
            bindings,
            RuleAction::Remove,
            "remove",
            Symbol::Remove,
            named(tessera_i18n::ids::UI_RULES_REMOVE_FOR),
        ))
}

pub(super) fn rule_row(
    bindings: &mut Commands,
    state: &RulesState,
    list: &NodeId,
    rows: &[RuleRow],
    place: usize,
    orderable: bool,
    index: usize,
) -> TreeNode {
    let row = &rows[place];
    let id = list.keyed("row", row_key(rows, place));
    // The handle and the place of an area rule: the first one that matches decides.
    let order = orderable.then(|| state.area_index(row)).flatten();
    let shadowed =
        (orderable && order.is_some_and(|idx| state.is_area_rule_shadowed(idx))).then(|| {
            TreeNode::new(id.child("shadowed"), NodeKind::Note)
                .with_symbol(Symbol::Warning)
                .with_level(Level::Warning)
                .with_text(TextRef::new(tessera_i18n::ids::UI_RULES_SHADOWED_WARNING))
        });
    let idle = state.idle_workspace_reason(row).map(|reason| {
        TreeNode::new(id.child("idle"), NodeKind::Note)
            .with_symbol(Symbol::Warning)
            .with_level(Level::Warning)
            .with_text(TextRef::verbatim(reason))
    });
    let mut unmoved: Vec<_> = [true, false]
        .into_iter()
        .filter(|_| orderable)
        .filter_map(|earlier| unmoved(state, &id, row, earlier))
        .collect();
    unmoved.dedup_by(|later, earlier| later.id == earlier.id);
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_look(Look::RuleRow)
        .with_accessible_name(TextRef::verbatim(state.row_label(row)))
        .with_layout(LayoutSpec {
            align: Align::Center,
            gap: Some(Spacing::RowPadH),
            // `.rule-row` keeps one line in the wide form; the narrow one wraps (`flex-wrap`),
            // so the handle, the place, the icon and the words stay on the first line and
            // the controls (`.ctl { flex: 1 0 100% }`) take the second.
            wrap: false,
            compact: Compact::Wrap,
            // The rows of one card are a hairline apart.
            divider: true,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(copy(state, &id, row, order, unmoved))
        .with_children(shadowed)
        .with_children(idle)
        .with_child(controls(bindings, index, state, &id, row, orderable))
}
