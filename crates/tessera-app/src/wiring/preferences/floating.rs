// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating-rule and workspace-assignment changes from the preferences
//! window.

use super::*;
use crate::wiring::frame_conciliation::trace::RelayoutCause;

mod assignments;
mod open_windows;
use open_windows::{apply_rule_to_open_windows, release_all_deferred};

/// Applies a floating-rule or workspace-assignment change.
pub(super) fn apply(
    session: &mut App,
    change: PreferencesChange,
) -> Result<Option<Announcement>, AppError> {
    match change {
        PreferencesChange::SetRules(rules) => set_rules(session, rules),
        // A new rule joins the list its effect belongs to; the other rules
        // keep their fields.
        PreferencesChange::AddRule {
            app,
            condition,
            effect,
            open_in_main,
            sticky,
            open_fullscreen,
            float_placement,
        } => add_rule(
            session,
            app,
            condition,
            effect,
            tessera_ui::preferences::RuleBehavior {
                open_in_main,
                sticky,
                open_fullscreen,
                float_placement,
            },
        ),
        PreferencesChange::ReplaceRule {
            source,
            title_position,
            app,
            condition,
            effect,
            open_in_main,
            sticky,
            open_fullscreen,
            float_placement,
        } => replace_rule(
            session,
            source,
            title_position,
            app,
            condition,
            effect,
            tessera_ui::preferences::RuleBehavior {
                open_in_main,
                sticky,
                open_fullscreen,
                float_placement,
            },
        ),
        PreferencesChange::ApplyRuleToOpenWindows {
            app,
            condition,
            effect,
        } => apply_rule_to_open_windows(session, app, condition, effect),
        // Removing one rule keeps the rest of the list, its titles, its
        // preserved template, and the list mode intact. The removal is
        // explicit and recoverable: the removed rule is returned by the
        // configuration API so the UI can restore it later.
        PreferencesChange::RemoveFloatingRule { index } => remove_rule(session, index),
        PreferencesChange::SetFloatingRuleTitles { index, titles } => {
            set_rule_titles(session, index, titles)
        }
        // Restoring puts the rule back at its original index, together with
        // its preserved template, and persists the result.
        PreferencesChange::RestoreFloatingRule { removed } => restore_rule(session, removed),
        PreferencesChange::SetRuleEnabled { source, enabled } => {
            set_rule_enabled(session, source, enabled)
        }
        PreferencesChange::SetFloatingIsBlacklist(val) => set_blacklist(session, val),
        PreferencesChange::SetWorkspaceAssignments(rows) => {
            assignments::set_workspace_assignments(session, rows)
        }
        PreferencesChange::RemoveWorkspaceAssignment { index } => {
            assignments::remove_workspace_assignment(session, index)
        }
        PreferencesChange::MoveWorkspaceAssignment { index, to } => {
            assignments::move_workspace_assignment(session, index, to)
        }
        PreferencesChange::RestoreWorkspaceAssignment { index, row } => {
            assignments::restore_workspace_assignment(session, index, row)
        }
        _ => Err(misrouted()),
    }
}

/// Applies the floating-rule preferences to the configuration.
///
/// The configuration models a single float list plus its polarity, so a
/// separate include/exclude pair has nowhere to live. A rule the
/// configuration cannot represent is refused instead of being dropped.
fn set_rules(session: &mut App, rules: RuleFields) -> Result<Option<Announcement>, AppError> {
    if !rules.include_rules.trim().is_empty() || !rules.exclude_rules.trim().is_empty() {
        // The configuration models a single float list plus its polarity; a
        // separate include/exclude pair has nowhere to live.
        return Err(unsupported("floating"));
    }

    let requested_ids = parse_rule_list(&rules.float_rules).map_err(|_| unsupported("floating"))?;

    // SetRules carries IDs only, not an occurrence identity. Refuse to
    // reduce a duplicated ID's multiplicity: the removed occurrence may
    // own distinct titles or preserved YAML extension data.
    let mut requested_counts = std::collections::HashMap::<&str, usize>::new();
    for id in &requested_ids {
        *requested_counts.entry(id).or_default() += 1;
    }
    let mut existing_counts = std::collections::HashMap::<&str, usize>::new();
    for bundle in &session.store.config.floating {
        *existing_counts.entry(&bundle.bundle_id).or_default() += 1;
    }
    if existing_counts.iter().any(|(id, existing_count)| {
        *existing_count > 1
            && requested_counts.get(id).copied().unwrap_or_default() < *existing_count
    }) {
        return Err(unsupported("floating"));
    }
    for (index, bundle) in session.store.config.floating.iter().enumerate() {
        let existing_count = existing_counts
            .get(bundle.bundle_id.as_str())
            .copied()
            .unwrap_or_default();
        let requested_count = requested_counts
            .get(bundle.bundle_id.as_str())
            .copied()
            .unwrap_or_default();
        if requested_count >= existing_count {
            continue;
        }

        let has_typed_titles = !bundle.window_titles.is_empty();
        let has_preserved_mapping = session
            .store
            .config
            .extra
            .get("floating")
            .and_then(|value| match value {
                tessera_config::RawValue::Sequence(entries) => entries.get(index),
                _ => None,
            })
            .is_some_and(|entry| matches!(entry, tessera_config::RawValue::Mapping(_)));
        if has_typed_titles || has_preserved_mapping {
            return Err(unsupported("floating"));
        }
    }

    let mut occurrences = std::collections::HashMap::<String, usize>::new();
    let new_floating: Vec<FloatingBundle> = requested_ids
        .into_iter()
        .map(|id| {
            let occurrence = occurrences.entry(id.clone()).or_default();
            let existing = session
                .store
                .config
                .floating
                .iter()
                .filter(|bundle| bundle.bundle_id == id)
                .nth(*occurrence)
                .cloned();
            *occurrence += 1;
            existing.unwrap_or_else(|| FloatingBundle {
                bundle_id: id,
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            })
        })
        .collect();

    let prev_config = session.store.config.clone();
    let floating_changed = prev_config.floating != new_floating;
    session.store.config.floating = new_floating;
    // When the rule is off, keep the selected size so turning it back on restores it.
    if let Some(threshold) = rules.small_window_threshold {
        session.store.config.small_window_size =
            tessera_settings::limits::small_window_size(threshold);
    }
    session.store.config.float_small_windows = rules.small_window_threshold.is_some();
    let size_changed = prev_config.float_small_windows != session.store.config.float_small_windows
        || prev_config.small_window_size != session.store.config.small_window_size;
    session.store.save_or_restore(prev_config)?;
    if floating_changed {
        release_all_deferred(session);
    }
    if size_changed {
        session.observe_backend()?;
        session.retile_all(RelayoutCause::Preferences)?;
    }
    Ok(None)
}

fn restore_rule(
    session: &mut App,
    removed: tessera_settings::RemovedFloatingRule,
) -> Result<Option<Announcement>, AppError> {
    session.store.restore_floating_rule(removed)?;
    release_all_deferred(session);
    Ok(None)
}

fn set_blacklist(session: &mut App, val: bool) -> Result<Option<Announcement>, AppError> {
    session.store.config.floating_is_blacklist = val;
    save_and_apply(session, |session| {
        release_all_deferred(session);
        session.observe_backend()?;
        session.retile_all(RelayoutCause::Preferences)
    })
}

mod rule_edits;
#[cfg(test)]
mod tests;
use rule_edits::{add_rule, remove_rule, replace_rule, set_rule_enabled, set_rule_titles};
