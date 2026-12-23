// SPDX-License-Identifier: GPL-3.0-or-later
use crate::preferences::pages::about::Action as A;

use super::table::K;
use super::table::anchor;
use super::*;

mod descriptors;
mod state;
use descriptors::names_row;
pub use descriptors::{descriptor_violations, page_conditions};
pub use state::{operate_through_state, state_built_anchors};

/// The rows whose change the list of unsaved edits names by the group they belong
/// to, not by the title of the row: the arrangement switch is a whole sentence in
/// the window, the window titles `layouts.workspace-layouts` with the label of
/// the per-workspace switch where the search lists it by a heading, and every
/// change of the window rules (the list mode and the small-window rule too) is
/// one control, named by the label of the rules; the order of the area rules is
/// the workspace assignments' control, under the title of its own heading. The
/// rows the search lists under their own label keep the
/// control's title in the list of unsaved edits.
const NAMED_BY_GROUP: [(&str, tessera_i18n::Message); 14] = [
    (K::ShowTrayIcon.id(), K::ShowTrayIcon.label_id()),
    (
        K::Arrangement.id(),
        tessera_i18n::ids::UI_SECTION_ARRANGEMENT,
    ),
    (
        "layouts.workspace-layouts",
        tessera_i18n::ids::UI_LABEL_PER_WORKSPACE_LAYOUTS,
    ),
    (
        "rules.small-windows",
        tessera_i18n::ids::UI_LABEL_FLOATING_APPLICATIONS,
    ),
    (
        "rules.area-order",
        tessera_i18n::ids::UI_LABEL_WORKSPACE_ASSIGNMENTS,
    ),
    (
        "session.follow-space",
        tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS,
    ),
    (
        K::HudDuration.id(),
        tessera_i18n::ids::UI_LABEL_HUD_DURATION,
    ),
    (
        K::IgnoreMenuBar.id(),
        tessera_i18n::ids::UI_LABEL_IGNORE_MENU_BAR,
    ),
    (
        K::MainPaneRatio.id(),
        tessera_i18n::ids::UI_LABEL_MAIN_PANE_RATIO,
    ),
    (
        K::MouseSwapsWindows.id(),
        tessera_i18n::ids::UI_LABEL_MOUSE_SWAPS_WINDOWS,
    ),
    (
        K::NotificationStyle.id(),
        tessera_i18n::ids::UI_LABEL_NOTIFICATION_STYLE,
    ),
    (
        "spacing.window-margins",
        tessera_i18n::ids::UI_LABEL_WINDOW_MARGINS,
    ),
    (
        anchor(A::ResetLayouts),
        tessera_i18n::ids::UI_TRAY_RESET_LAYOUTS,
    ),
    (anchor(A::Quit), tessera_i18n::ids::UI_TRAY_QUIT),
];

/// Search rows of the search index that only move the focus to a
/// control another row owns (or, for the decorations, to a choice drawn only where
/// decorations can be hidden): they are not rows of the table nor anchors a page draws.
const SEARCH_ONLY: [&str; 9] = [
    "session.windows-monitors",
    "spacing.window-decorations",
    "layouts.add",
    "layouts.capacity",
    "layouts.custom",
    "rules.new",
    "rules.test",
    "rules.unlisted",
    "about.hidden",
];

/// Every row `SECTIONS` makes searchable has exactly one entry of the table,
/// and every control id the table's changes name is a title of a row that
/// reports it.
pub fn preference_rows_cover_the_sections() {
    let localizer = Localizer::with_locale("en");
    let index = build_search_index(&localizer);
    let declared: Vec<String> = index
        .entries()
        .iter()
        .map(|entry| entry.key.clone())
        .filter(|key| !SEARCH_ONLY.contains(&key.as_str()))
        .collect();
    let rows = preference_rows();
    let table: BTreeSet<&str> = rows.iter().map(|row| row.anchor.as_str()).collect();
    assert_eq!(
        table.len(),
        rows.len(),
        "the rows-actions table names a row twice"
    );
    let declared: BTreeSet<&str> = declared.iter().map(String::as_str).collect();
    let uncovered: Vec<_> = declared.difference(&table).collect();
    let unknown: Vec<_> = table.difference(&declared).collect();
    assert!(
        uncovered.is_empty() && unknown.is_empty(),
        "rows-actions table out of step with SECTIONS: rows without an action {uncovered:?}, \
         actions without a row {unknown:?}"
    );
    assert_eq!(
        SECTIONS
            .iter()
            .filter(|section| index
                .entries()
                .iter()
                .any(|entry| entry.section == section.id))
            .count(),
        SECTIONS.len(),
        "a section declares no row"
    );
    let mut reporting: BTreeMap<&'static str, Vec<&str>> = BTreeMap::new();
    for row in &rows {
        for change in row_changes(row) {
            // The generic wording: the index above is built with the default session terms.
            let id = preference_control_id(&change, Default::default()).as_str();
            assert_ne!(
                localizer.text(id),
                id,
                "{}: control id {id} is not in the catalog",
                row.anchor
            );
            reporting.entry(id).or_default().push(&row.anchor);
        }
    }
    let titles: BTreeMap<&str, &str> = index
        .entries()
        .iter()
        .map(|entry| (entry.key.as_str(), entry.label.as_str()))
        .collect();
    // Rows of one group may share a name (the four paddings are one control).
    let untitled: Vec<_> = reporting
        .iter()
        .filter(|(id, anchors)| {
            let name = localizer.text(id);
            !anchors.iter().any(|anchor| {
                titles.get(anchor) == Some(&name.as_str())
                    || NAMED_BY_GROUP
                        .iter()
                        .any(|(name, group)| name == anchor && group.as_str() == **id)
            })
        })
        .collect();
    assert!(
        untitled.is_empty(),
        "control ids that name no row reporting them: {untitled:?}"
    );
}

/// The control id of every control of every page of `SECTIONS`, in page order:
/// the anchor each provider's row of it must carry.
pub fn section_control_ids() -> Vec<String> {
    let mut ui = UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let draft = PreferencesDraft::from_model(ui);
    let localizer = Localizer::with_locale("en");
    draft
        .pages(&localizer)
        .iter()
        .flat_map(|page| page.controls.iter().map(|control| control.id.clone()))
        .collect()
}

/// The stable core ids of every searchable row in `SECTIONS`.
pub fn searchable_anchors() -> Vec<String> {
    build_search_index(&Localizer::with_locale("en"))
        .entries()
        .iter()
        .map(|entry| entry.key.clone())
        .filter(|key| !SEARCH_ONLY.contains(&key.as_str()))
        .collect()
}

/// `found` (what a provider realized, in any order) is exactly `expected`:
/// none missing, none extra, none twice.
pub fn anchors_match(expected: &[String], found: &[String]) {
    let found_set: BTreeSet<&str> = found.iter().map(String::as_str).collect();
    let expected_set: BTreeSet<&str> = expected.iter().map(String::as_str).collect();
    let missing: Vec<_> = expected_set.difference(&found_set).collect();
    let extra: Vec<_> = found_set.difference(&expected_set).collect();
    assert!(
        missing.is_empty() && extra.is_empty() && found.len() == found_set.len(),
        "anchors out of step with SECTIONS: missing {missing:?}, extra {extra:?}, {} found for {} ids",
        found.len(),
        found_set.len()
    );
}

fn row_changes(row: &PreferenceRow) -> Vec<PreferencesChange> {
    let mut changes: Vec<PreferencesChange> = match &row.action {
        RowAction::Persisted(make) | RowAction::Session(make) | RowAction::MainPane(make) => {
            vec![make(true), make(false)]
        }
        RowAction::Launches(change) => vec![change.clone()],
        RowAction::ViewOnly(_) => Vec::new(),
    };
    changes.extend(row.refused.clone());
    changes
}

/// Dispatches every change of the table through the application layer
/// (`apply` is one fresh session per call): persisted rows save the two
/// variants as different values that survive a reload, session rows leave the
/// file alone, main pane rows do one or the other as [`main_pane_destination`]
/// of the configuration before the change says, refused changes leave the
/// configuration unchanged.
pub fn preference_rows_dispatch<C>(apply: &mut dyn FnMut(PreferencesChange) -> RowOutcome<C>)
where
    C: std::fmt::Debug + PartialEq,
    for<'a> &'a C: Into<Settings>,
{
    let localizer = Localizer::with_locale("en");
    for row in preference_rows() {
        let anchor = &row.anchor;
        match &row.action {
            RowAction::Persisted(make) => {
                let mut saved = Vec::new();
                for on in [true, false] {
                    let outcome = apply(make(on));
                    assert_eq!(outcome.result, Ok(()), "{anchor}: {on} is refused");
                    assert_eq!(
                        outcome.reloaded, outcome.after,
                        "{anchor}: {on} does not survive a reload"
                    );
                    saved.push(outcome.reloaded);
                }
                assert_ne!(
                    saved[0], saved[1],
                    "{anchor}: the two values are saved as one"
                );
            }
            RowAction::Session(make) => {
                for on in [true, false] {
                    let outcome = apply(make(on));
                    assert_eq!(outcome.result, Ok(()), "{anchor}: {on} is refused");
                    assert_eq!(
                        outcome.after, outcome.before,
                        "{anchor}: a session-only change reached the configuration"
                    );
                }
            }
            RowAction::MainPane(make) => {
                let mut saved = Vec::new();
                for on in [true, false] {
                    let outcome = apply(make(on));
                    assert_eq!(outcome.result, Ok(()), "{anchor}: {on} is refused");
                    let model = PreferencesModel::from_config(&outcome.before, &localizer);
                    if main_pane_destination(&model) == AdjustmentDestination::SessionOnly {
                        assert_eq!(
                            outcome.after, outcome.before,
                            "{anchor}: the page says session only, the change reached the configuration"
                        );
                    } else {
                        assert_eq!(
                            outcome.reloaded, outcome.after,
                            "{anchor}: the page says saved, {on} does not survive a reload"
                        );
                        saved.push(outcome.reloaded);
                    }
                }
                if let [first, second] = saved.as_slice() {
                    assert_ne!(first, second, "{anchor}: the two values are saved as one");
                }
            }
            RowAction::Launches(_) | RowAction::ViewOnly(_) => {}
        }
        if let Some(refused) = &row.refused {
            let outcome = apply(refused.clone());
            assert!(outcome.result.is_err(), "{anchor}: {refused:?} is accepted");
            assert_eq!(
                outcome.after, outcome.before,
                "{anchor}: a refused change altered the configuration"
            );
            assert_eq!(
                outcome.reloaded, outcome.before,
                "{anchor}: a refused change altered the saved file"
            );
        }
    }
}

/// A provider's driver of one row: the change it reported or the rejection it
/// showed, `None` when the provider has no such control.
pub type RowOperator<'a> =
    dyn FnMut(&str, RowInput<'_>) -> Option<Result<PreferencesChange, ChangeFailure>> + 'a;

/// The controls a provider built for the preferences window, as the anchors its tree carries.
///
/// The conformance harness feeds these to [`descriptor_violations`], so an accessor must report
/// the controls of the provider's REAL built tree: a provider cannot claim rows it never draws,
/// and drawing a control no row describes is a violation. Each provider test keeps a thin
/// implementation next to its conformance test; the shared contract stays in the table.
pub trait BuiltAnchors {
    /// Anchors of the controls the provider built, in the order its tree carries them.
    fn built_anchors(&self) -> Vec<String>;
}

/// A provider's controls against the table. `operate` drives the provider's
/// control of a row with a plain input and answers the change it reported or
/// the rejection it showed; `None` says the provider has no such control.
/// `built` reports the anchors of the provider's real built controls and
/// `exemptions` names, with a reason each, the rows the provider deliberately
/// does not build; [`descriptor_violations`] decides what each side must cover.
pub fn provider_rows_conform(
    localizer: &Localizer,
    built: &impl BuiltAnchors,
    exemptions: &[(&str, &str)],
    operate: &mut RowOperator<'_>,
) {
    for row in preference_rows() {
        let anchor = row.anchor.as_str();
        let (Some(drive), RowAction::Persisted(make)) = (&row.drive, &row.action) else {
            continue;
        };
        match drive {
            Drive::Toggle => {
                for on in [true, false] {
                    match operate(anchor, RowInput::Toggle(on)) {
                        None => {}
                        Some(reported) => assert_eq!(
                            reported,
                            Ok(make(on)),
                            "{anchor}: the control reports another change for {on}"
                        ),
                    }
                }
            }
            Drive::Text {
                valid,
                reject,
                error_id,
                recorded,
            } => {
                match operate(anchor, RowInput::Text(valid)) {
                    None => {
                        continue;
                    }
                    Some(reported) => assert_eq!(
                        reported,
                        Ok(make(true)),
                        "{anchor}: the control reports another change for {valid:?}"
                    ),
                }
                let refusal = operate(
                    anchor,
                    RowInput::Invalid {
                        text: reject,
                        message: &localizer.text(error_id),
                    },
                );
                if *recorded && refusal.is_none() {
                    continue;
                }
                assert_eq!(
                    refusal
                        .as_ref()
                        .and_then(|result| result.as_ref().err())
                        .map(ToString::to_string),
                    Some(localizer.text(error_id)),
                    "{anchor}: the rendered rejection differs from {error_id}"
                );
                assert_eq!(
                    refusal,
                    Some(Err(ChangeFailure::Rejected(localizer.text(error_id)))),
                    "{anchor}: {reject:?} is not rejected with {error_id}"
                );
            }
        }
    }
    let built_anchors = built.built_anchors();
    let rows: BTreeSet<String> = preference_rows()
        .into_iter()
        .map(|row| row.anchor)
        .collect();
    // The provider's controls a row describes: the pages draw structural parts of their own —
    // the base-key boxes under the shortcuts heading, the layout tiles, the rules listing, the
    // conditional sub-fields — that no table row speaks for and no exemption may name.
    let built: Vec<&str> = built_anchors
        .iter()
        .map(String::as_str)
        .filter(|anchor| {
            names_row(anchor, &rows)
                || crate::preferences::pages::shortcuts::is_shortcut_anchor(anchor)
        })
        .collect();
    let violations = descriptor_violations(&built, exemptions);
    assert!(
        violations.is_empty(),
        "the provider's controls and the shared table disagree: {violations:?}"
    );
}

/// What driving one input through the state of a page came to: the change the page sent or
/// the refusal under the row, `None` when the page has no such control.
pub type Driven = Option<Result<PreferencesChange, ChangeFailure>>;
