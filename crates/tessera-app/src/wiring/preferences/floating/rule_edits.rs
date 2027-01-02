// SPDX-License-Identifier: GPL-3.0-or-later
//! Edits of one floating rule: adding, replacing, retitling and enabling it.

use tessera_ui::preferences::{HeldEntry, ReplacePlan, RuleCondition, RuleEffect, RuleSource};

use crate::wiring::frame_conciliation::trace::RelayoutCause;

use super::super::*;
use super::assignments::save_assignments;
use super::open_windows::{defer_open_windows, release_all_deferred};

/// Adds one window rule: the application it names, what it matches, and what
/// it does to the windows it reaches.
///
/// The rule joins the list its effect belongs to: a floating rule in
/// `floating`, a workspace rule in `workspace-assignments`. The other rules
/// keep their fields, and the whole change is one write, so a write that
/// fails before the file is replaced leaves the configuration as it was.
pub(super) fn add_rule(
    session: &mut App,
    app: String,
    condition: RuleCondition,
    effect: RuleEffect,
    behavior: tessera_ui::preferences::RuleBehavior,
) -> Result<Option<Announcement>, AppError> {
    let app = app.trim();
    if app.is_empty() {
        return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
    }
    let titles = condition.titles();
    let previous_rules = session.store.rule_set();

    match effect {
        // With a whitelist a listed window is the one that tiles, so the rule
        // the reader labelled "float" would do the opposite. The editor shows
        // the refusal instead of saving it.
        RuleEffect::Float if !session.store.config.floating_is_blacklist => {
            return Err(AppError::new(
                tessera_i18n::ids::ERROR_APP_RULE_FLOATING_WHITELIST,
            ));
        }
        RuleEffect::Float => {
            session.observe_backend()?;
            let previous = session.store.config.clone();
            session.store.config.floating.push(FloatingBundle {
                bundle_id: app.to_owned(),
                window_titles: titles,
                enabled: true,
                open_in_main: behavior.open_in_main,
                sticky: behavior.sticky,
                open_fullscreen: behavior.open_fullscreen,
                float_placement: behavior.float_placement,
            });
            session.store.save_or_restore(previous)?;
            defer_open_windows(session, &previous_rules);
        }
        RuleEffect::Workspace(workspace) => {
            if !crate::wiring::workspace::assignments::supports_destination(session, &workspace) {
                return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
            }
            let mut rules = session.store.config.window_workspaces();
            rules.push(tessera_core::rules::WorkspaceRule {
                id: app.to_owned(),
                window_titles: titles,
                destination: workspace,
                scope: None,
                enabled: true,
            });

            save_assignments(session, &rules)?;
        }
        // The configuration keeps one list per effect, so a rule that floats
        // a window on a workspace has nowhere to live yet.
        RuleEffect::Both(_) => {
            return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
        }
    }

    Ok(None)
}

/// Rewrites one row of the rules page: what it matches and what it does.
///
/// `title_position` is the row's place among the rows of its own entry. A row
/// whose effect keeps it in the same list is rewritten where it is (the entry
/// keeps its position and its saved extra fields); a row that changes list
/// leaves its old entry, and only its own title when the entry holds several,
/// and joins the end of the other list. Both lists are written once, so a
/// write that fails leaves the configuration as it was.
pub(super) fn replace_rule(
    session: &mut App,
    source: RuleSource,
    title_position: usize,
    app: String,
    condition: RuleCondition,
    effect: RuleEffect,
    behavior: tessera_ui::preferences::RuleBehavior,
) -> Result<Option<Announcement>, AppError> {
    let app = app.trim().to_owned();
    if app.is_empty() {
        return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
    }
    match &effect {
        RuleEffect::Both(_) => {
            return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
        }
        RuleEffect::Float if !session.store.config.floating_is_blacklist => {
            return Err(AppError::new(
                tessera_i18n::ids::ERROR_APP_RULE_FLOATING_WHITELIST,
            ));
        }
        RuleEffect::Float | RuleEffect::Workspace(_) => {}
    }
    session.observe_backend()?;
    let previous_rules = session.store.rule_set();
    let previous = session.store.config.clone();
    let mut assignments = session.store.config.window_workspaces();
    let mut assignments_changed = false;

    // What the entry of the row holds now.
    let held = match source {
        RuleSource::Floating { index } => {
            session
                .store
                .config
                .floating
                .get(index)
                .map(|bundle| HeldEntry {
                    titles: bundle.window_titles.len(),
                    enabled: bundle.enabled,
                    app: bundle.bundle_id.clone(),
                    destination: None,
                })
        }
        RuleSource::Assignment { index } => assignments.get(index).map(|rule| HeldEntry {
            titles: rule.window_titles.len(),
            enabled: rule.enabled,
            app: rule.id.clone(),
            destination: Some(rule.destination.clone()),
        }),
    }
    .ok_or_else(|| AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED))?;

    if let RuleEffect::Workspace(destination) = &effect
        && !crate::wiring::workspace::assignments::accepts_destination_edit(
            session,
            held.destination.as_ref(),
            destination,
        )
    {
        return Err(AppError::new(tessera_i18n::ids::ERROR_APP_RULE_UNSUPPORTED));
    }

    match ReplacePlan::new(&held, source, &app, &condition, effect.clone()) {
        ReplacePlan::InPlace { sole, app, titles } => {
            let first = titles.first().cloned().unwrap_or_default();
            let (entry_app, entry_titles) = match source {
                RuleSource::Floating { index } => {
                    let entry = &mut session.store.config.floating[index];
                    entry.open_in_main = behavior.open_in_main;
                    entry.sticky = behavior.sticky;
                    entry.open_fullscreen = behavior.open_fullscreen;
                    entry.float_placement = behavior.float_placement;
                    (&mut entry.bundle_id, &mut entry.window_titles)
                }
                RuleSource::Assignment { index } => {
                    assignments_changed = true;
                    let entry = &mut assignments[index];
                    if let RuleEffect::Workspace(destination) = &effect {
                        entry.destination = destination.clone();
                    }
                    (&mut entry.id, &mut entry.window_titles)
                }
            };
            *entry_app = app;
            if sole {
                *entry_titles = titles;
            } else if let Some(slot) = entry_titles.get_mut(title_position) {
                *slot = first;
            }
        }
        ReplacePlan::Move {
            sole,
            app,
            titles,
            enabled,
            effect,
        } => {
            // The row leaves its entry: the entry goes whole when the row is
            // all of it, otherwise only the row's title does.
            match source {
                RuleSource::Floating { index } => {
                    if sole {
                        session.store.config.remove_floating_rule(index);
                    } else {
                        let titles = &mut session.store.config.floating[index].window_titles;
                        if title_position < titles.len() {
                            titles.remove(title_position);
                        }
                    }
                }
                RuleSource::Assignment { index } => {
                    if sole {
                        assignments.remove(index);
                    } else {
                        let titles = &mut assignments[index].window_titles;
                        if title_position < titles.len() {
                            titles.remove(title_position);
                        }
                    }
                    assignments_changed = true;
                }
            }
            match effect {
                RuleEffect::Float => {
                    session.store.config.floating.push(FloatingBundle {
                        bundle_id: app,
                        window_titles: titles,
                        enabled,
                        open_in_main: behavior.open_in_main,
                        sticky: behavior.sticky,
                        open_fullscreen: behavior.open_fullscreen,
                        float_placement: behavior.float_placement,
                    });
                }
                RuleEffect::Workspace(destination) => {
                    assignments.push(tessera_core::rules::WorkspaceRule {
                        id: app,
                        window_titles: titles,
                        destination,
                        scope: None,
                        enabled,
                    });
                    assignments_changed = true;
                }
                RuleEffect::Both(_) => {
                    unreachable!("a rule that floats and moves was refused above")
                }
            }
        }
    }

    if assignments_changed {
        session.store.config.set_window_workspaces(&assignments);
    }
    session.store.save_or_restore(previous)?;
    defer_open_windows(session, &previous_rules);
    Ok(None)
}

/// Applies a rule that was just saved to the windows that are open now.
pub(super) fn remove_rule(
    session: &mut App,
    index: usize,
) -> Result<Option<Announcement>, AppError> {
    if !session.store.remove_floating_rule(index)? {
        return Err(unsupported("floating"));
    }
    release_all_deferred(session);
    Ok(None)
}

/// Rewrites the titles of one rule in place: the rule keeps its position, and
/// `save` re-attaches its saved extra fields because the id still matches.
pub(super) fn set_rule_titles(
    session: &mut App,
    index: usize,
    titles: Vec<String>,
) -> Result<Option<Announcement>, AppError> {
    if titles.iter().any(|title| title.trim().is_empty()) {
        return Err(unsupported("floating"));
    }
    let previous = session.store.config.clone();
    session
        .store
        .config
        .floating
        .get_mut(index)
        .ok_or_else(|| unsupported("floating"))?
        .window_titles = titles;
    session.store.save_or_restore(previous)?;
    release_all_deferred(session);
    Ok(None)
}

/// Turns one rule on or off. Only the switch changes: the rule keeps its
/// position and its saved fields, and an enabled rule writes no field.
pub(super) fn set_rule_enabled(
    session: &mut App,
    source: RuleSource,
    enabled: bool,
) -> Result<Option<Announcement>, AppError> {
    match source {
        RuleSource::Floating { index } => {
            let previous = session.store.config.clone();
            session
                .store
                .config
                .floating
                .get_mut(index)
                .ok_or_else(|| unsupported("floating"))?
                .enabled = enabled;
            session.store.save_or_restore(previous)?;
            release_all_deferred(session);
        }
        RuleSource::Assignment { index } => {
            let mut rules = session.store.config.window_workspaces();
            rules
                .get_mut(index)
                .ok_or_else(|| unsupported("workspace-assignments"))?
                .enabled = enabled;
            save_assignments(session, &rules)?;
        }
    }
    session.observe_backend()?;
    session.retile_all(RelayoutCause::Preferences)?;
    Ok(None)
}
