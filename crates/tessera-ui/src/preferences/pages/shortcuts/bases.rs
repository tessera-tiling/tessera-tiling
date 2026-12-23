// SPDX-License-Identifier: GPL-3.0-or-later
//! The base combinations fold of the Shortcuts page.

use super::*;
use crate::preferences::shortcuts::modifier_label;

/// One base combination, a row: its name, how many shortcuts use it (or how to create it)
/// under it, one group of a box per key at the end, and why the last edit of it was refused.
pub(super) fn base_group(
    bindings: &mut Bindings,
    bases: &NodeId,
    model: &PreferencesModel,
    state: &ShortcutsState,
    number: u8,
) -> TreeNode {
    let names = model.general.terms.modifier_names;
    let id = bases.keyed("group", number.to_string());
    let slot = number.checked_sub(1).map_or(usize::MAX, usize::from);
    let held = model
        .shortcuts
        .modifier_groups
        .get(slot)
        .and_then(|group| group.as_deref());
    let title = TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASE)
        .arg("number", TextArg::Count(i64::from(number)));
    let uses = if held.is_none() {
        TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASE_UNSET)
    } else {
        TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASE_USES).arg(
            "count",
            TextArg::Count(
                i64::try_from(
                    model
                        .shortcuts
                        .modifier_group_uses
                        .get(slot)
                        .copied()
                        .unwrap_or_default(),
                )
                .unwrap_or(i64::MAX),
            ),
        )
    };
    let keys_id = id.child("keys");
    let keys = BASE_KEYS
        .iter()
        .enumerate()
        .map(|(index, (name, key))| {
            bindings
                .control(
                    keys_id.keyed("key", *name),
                    NodeKind::Switch,
                    Message::Key(number, index),
                )
                .with_text(base_key_text(*key, names))
                .with_look(Look::CaptionedCheckbox)
                .with_accessible_name(
                    TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASE_KEY_FOR)
                        .arg("base", TextArg::Text(title.clone()))
                        .arg("key", TextArg::Text(base_key_text(*key, names))),
                )
                .with_state(NodeState::Checked(
                    held.is_some_and(|held| held.iter().any(|holds| holds == name)),
                ))
                .with_anchor(base_key_anchor(number, name))
        })
        .collect::<Vec<_>>();
    let refusal = state
        .base_refused
        .iter()
        .filter(|(refused, _)| *refused == number)
        .map(|(_, reason)| {
            TreeNode::new(id.child("refusal"), NodeKind::Note)
                .with_level(Level::Failure)
                .with_live(Live::Assertive)
                .with_text(reason.clone())
        });
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_layout(LayoutSpec {
            divider: true,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_text(title.clone())
        .with_child(TreeNode::new(id.child("description"), NodeKind::Note).with_text(uses))
        .with_children(refusal)
        .with_child(
            TreeNode::new(keys_id, NodeKind::Group)
                .with_accessible_name(title)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::Tight),
                    min_width: None,
                    title_inset: None,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(keys),
        )
}

/// Whether the folds of the page start open. They start closed.
pub(super) const DEFAULT_OPEN: bool = false;

/// Summarizes active base modifier combinations (`Mod1..Mod4`) for the closed fold header.
#[must_use]
pub fn active_bases_summary(model: &PreferencesModel) -> Option<String> {
    let names = model.general.terms.modifier_names;
    let localizer = model.localizer();
    let parts: Vec<String> = (1..=BASE_GROUP_COUNT)
        .filter_map(|number| {
            let slot = usize::from(number.checked_sub(1)?);
            let held = model
                .shortcuts
                .modifier_groups
                .get(slot)
                .and_then(|group| group.as_deref())?;
            if held.is_empty() {
                return None;
            }
            Some(format!(
                "Mod{number}: {}",
                held.iter()
                    .map(|key| modifier_label(key, names, &localizer))
                    .collect::<Vec<_>>()
                    .join(crate::preferences::shortcuts::KEY_JOIN)
            ))
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

/// The fold of the base combinations under the page `page`: its header, with the note beside
/// its title that says what it holds.
pub(super) fn bases_fold(page: &NodeId) -> Fold {
    Fold::new(
        page.child("bases"),
        TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASES_TITLE),
        TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASES_SUMMARY),
        DEFAULT_OPEN,
    )
}

/// The fold `node` of the page `page` was pressed: it opens or closes. `false` when the node
/// names no fold of the page.
pub fn toggle_fold(state: &mut FoldState, page: &NodeId, node: &NodeId) -> bool {
    let fold = bases_fold(page);
    if &fold.id != node {
        return false;
    }
    state.toggle(&fold.id, fold.open);
    true
}

/// The base combinations: the header that opens them, with the note beside its title that
/// says what they are, over the hint and the four combinations.
pub(super) fn bases(
    bindings: &mut Bindings,
    page: &NodeId,
    model: &PreferencesModel,
    state: &ShortcutsState,
) -> TreeNode {
    let mut fold = bases_fold(page);
    bindings.0.insert(fold.id.clone(), Message::Bases);
    if !state.folds.is_open(&fold.id, fold.open)
        && let Some(summary) = active_bases_summary(model)
    {
        fold.summary = TextRef::verbatim(summary);
    }
    let id = fold.id.clone();
    // The hint is a row of its own, so it pads itself like the combinations under it.
    let body = vec![
        TreeNode::new(id.child("hint"), NodeKind::ListRow)
            .with_look(Look::Pad)
            // `.pad` has no least height: the hint is as high as its text and its padding.
            .with_layout(LayoutSpec {
                size: SizeRule::Intrinsic,
                ..LayoutSpec::of(NodeKind::ListRow)
            })
            .with_child(
                TreeNode::new(id.child("hint").child("text"), NodeKind::Note)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASES_HINT)),
            ),
    ]
    .into_iter()
    .chain((1..=BASE_GROUP_COUNT).map(|number| base_group(bindings, &id, model, state, number)))
    .collect();
    // The fold is one card, its header over the hint and the combinations (`.fold`).
    let mut card = fold
        .node(&state.folds, body)
        .with_look(Look::Carded)
        .with_heading(HeadingLevel::Two)
        .with_anchor("shortcuts.modifier-group");
    card.layout.flush = true;
    // `.fold .row` rows touch: their own border-top divides them.
    card.layout.gap = None;
    card
}
