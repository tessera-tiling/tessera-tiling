// SPDX-License-Identifier: GPL-3.0-or-later
//! The small-windows and other-windows sections of the Rules page.

use super::super::rows::{LINE_ROW, row_help};
use super::*;

/// The small-window rule: a row that says what it does, with the size, its unit and the switch
/// that floats the windows below that size at its end. The size only counts while the switch
/// is on: while it is off the help of the switch stays and a line under it says why the size is
/// off. `draft` is the text typed into the size that the page did not take.
pub(super) fn small_windows(
    bindings: &mut Commands,
    model: &PreferencesModel,
    id: NodeId,
    draft: Option<&str>,
) -> TreeNode {
    let floating = &model.floating;
    let (low, high) = NumericField::SmallWindowThreshold.bounds();
    let help = id.child("description");
    let reason = (!floating.float_small_windows)
        .then(|| TextRef::new(tessera_i18n::ids::UI_DISABLED_SMALL_WINDOW_THRESHOLD));
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_layout(LINE_ROW)
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_LABEL_FLOAT_SMALL_WINDOWS,
        ))
        .with_child(node(
            help.clone(),
            NodeKind::Note,
            tessera_i18n::ids::UI_TOOLTIP_FLOAT_SMALL_WINDOWS,
        ))
        .with_children(
            reason
                .clone()
                .map(|reason| row_help(id.child("reason"), reason)),
        )
        .with_child(
            command(
                bindings,
                Message::Threshold,
                id.child(SMALL_WINDOWS_THRESHOLD),
                NodeKind::Number,
                tessera_i18n::ids::UI_LABEL_SMALL_WINDOW_THRESHOLD,
            )
            .with_anchor(ControlId::RuleSmallThreshold.id())
            .with_box_only(true)
            .with_enabled(floating.float_small_windows)
            .with_disabled_reason(reason)
            .with_state(NodeState::Number(NumberState {
                value: floating.small_window_threshold,
                low,
                high,
                step: 1,
                draft: draft.map(str::to_owned),
            })),
        )
        .with_child(
            // `.unit`: the caption of the text scale, not the body.
            TreeNode::new(id.child("unit"), NodeKind::Info)
                .with_text(TextRef::new(length_unit_message_on(model.general.terms)))
                .with_layout(LayoutSpec {
                    text: Some(Text::Caption),
                    lead: Some(Spacing::OptionColumn),
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_child(
            command(
                bindings,
                Message::Small,
                id.child(SMALL_WINDOWS_SWITCH),
                NodeKind::Switch,
                tessera_i18n::ids::UI_LABEL_FLOAT_SMALL_WINDOWS,
            )
            .with_layout(LayoutSpec {
                lead: Some(Spacing::OptionColumn),
                ..LayoutSpec::of(NodeKind::Switch)
            })
            .with_state(NodeState::Checked(floating.float_small_windows))
            .with_anchor(ControlId::RuleSmallWindows.id())
            .with_described_by([help]),
        )
}

/// The default for the windows no rule names, and what it makes of the exceptions.
pub(super) fn others(
    bindings: &mut Commands,
    state: &RulesState,
    model: &PreferencesModel,
    page: &NodeId,
    threshold_draft: Option<&str>,
) -> TreeNode {
    let id = page.child("others");
    let card = id.child("card");
    let mode = card.child("mode");
    let choices = group(
        mode.clone(),
        tessera_i18n::ids::UI_LABEL_FLOATING_IS_BLACKLIST,
    )
    .with_anchor(ControlId::RuleBlacklist.id())
    // `.row.stack .copy label` starts at the edge of the options under it.
    .with_layout(LayoutSpec {
        title_inset: None,
        gap: Some(Spacing::Related),
        ..LayoutSpec::of(NodeKind::Group)
    })
    .with_child(
        command(
            bindings,
            Message::Default(true),
            mode.keyed("option", "tile"),
            NodeKind::Radio,
            tessera_i18n::ids::UI_RULES_MODE_TILE_UNLISTED,
        )
        .with_anchor("rules.mode-tile")
        .with_state(NodeState::Checked(model.floating.is_blacklist))
        .with_layout(LayoutSpec {
            flush: true,
            ..LayoutSpec::of(NodeKind::Radio)
        })
        // The line under the label stands right under it (`.check small`, no margin).
        .with_child(node(
            mode.keyed("option", "tile").child("hint"),
            NodeKind::Note,
            tessera_i18n::ids::UI_RULES_MODE_TILE_UNLISTED_HINT,
        )),
    )
    .with_child(
        command(
            bindings,
            Message::Default(false),
            mode.keyed("option", "float"),
            NodeKind::Radio,
            tessera_i18n::ids::UI_RULES_MODE_FLOAT_UNLISTED,
        )
        .with_anchor("rules.mode-float")
        .with_state(NodeState::Checked(!model.floating.is_blacklist))
        .with_layout(LayoutSpec {
            flush: true,
            ..LayoutSpec::of(NodeKind::Radio)
        })
        .with_child(node(
            mode.keyed("option", "float").child("hint"),
            NodeKind::Note,
            tessera_i18n::ids::UI_RULES_MODE_FLOAT_UNLISTED_HINT,
        )),
    );
    // What the choice makes of the exceptions is said under the options, in the same block, by
    // the help gap (the help gap), not the gap between two options.
    let note = state.default_note().map(|_| {
        let count = i64::try_from(state.exception_rows().len()).unwrap_or(i64::MAX);
        TreeNode::new(mode.child("default-note"), NodeKind::Note)
            .with_text(
                TextRef::new(tessera_i18n::ids::UI_RULES_DEFAULT_FLIPS)
                    .arg("count", TextArg::Count(count))
                    .arg("effect", TextArg::Text(state.exception_text())),
            )
            .with_layout(LayoutSpec {
                lead: Some(Spacing::Help),
                ..LayoutSpec::of(NodeKind::Note)
            })
    });
    group(id.clone(), tessera_i18n::ids::UI_RULES_OTHERS_TITLE)
        .with_heading(HeadingLevel::Two)
        .with_child(super::super::rows::card_at(
            card.clone(),
            vec![
                small_windows(bindings, model, small_windows_id(page), threshold_draft),
                choices.with_children(note),
            ],
        ))
}
