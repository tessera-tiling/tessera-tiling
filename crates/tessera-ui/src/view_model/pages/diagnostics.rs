// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure state of the diagnostics part of the About page: the state of the session, its
//! warnings, the controls this system leaves out and the report to copy.

use crate::layout_label;
use crate::preferences::{
    DebugRuntimeFacts, HiddenControlRow, PreferencesModel, area_rules_without_effect,
    debug_summary, diagnostic_snapshot_state, diagnostic_text, divergence_text, hidden_controls,
};
use std::rc::Rc;
use tessera_i18n::{FluentArgs, Localizer};

/// State and helpers for the rich Diagnostics pane.
pub struct DiagnosticsState {
    model: PreferencesModel,
    localizer: Rc<Localizer>,
}

impl DiagnosticsState {
    pub fn new(model: PreferencesModel, localizer: Rc<Localizer>) -> Self {
        Self { model, localizer }
    }

    fn runtime_facts(&self) -> DebugRuntimeFacts {
        self.model
            .debug
            .runtime
            .clone()
            .with_ui_choice(self.model.debug.ui_provider.as_ref())
    }

    pub fn snapshot_state_text(&self) -> String {
        self.localizer.text(
            diagnostic_snapshot_state(self.model.debug.diagnostic_summary.as_ref())
                .message()
                .as_str(),
        )
    }

    pub fn windows_count_text(&self) -> Option<String> {
        let summary = self.model.debug.diagnostic_summary.as_ref()?;
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", summary.window_count);
        Some(self.localizer.text_with("ui-debug-session-windows", &args))
    }

    /// The layout in use, the Session group's first line; `None` without a snapshot.
    pub fn layout_text(&self) -> Option<String> {
        let summary = self.model.debug.diagnostic_summary.as_ref()?;
        Some(layout_label(summary.layout, &self.localizer))
    }

    /// The title of the conflicts row of the Warnings card ("N shortcut conflicts"); `None`
    /// when there is no conflict.
    pub fn conflicts_title(&self) -> Option<String> {
        let count = crate::preferences::sections::shown_collisions(&self.model).len();
        if count == 0 {
            return None;
        }
        Some(
            crate::preferences::problems::Problem::Shortcuts
                .title(&self.model)
                .resolve(&self.localizer),
        )
    }

    /// The group that declares what this system does not offer: its title, the hint under it,
    /// one row per capability, and the sentence for when nothing is missing.
    pub fn hidden_controls_group(&self) -> HiddenControlsGroup {
        let mut args = FluentArgs::new();
        args.set("command", DEBUG_INFO_COMMAND);
        HiddenControlsGroup {
            title: self.localizer.text("ui-about-hidden-title"),
            hint: self.localizer.text_with("ui-about-hidden-hint", &args),
            rows: hidden_controls(&self.model, &self.localizer),
            none: self.localizer.text("ui-about-hidden-none"),
        }
    }

    /// Destination for the shortcut-conflict warning, when conflicts exist.
    pub fn shortcuts_link(&self) -> Option<crate::SectionId> {
        (!crate::preferences::sections::shown_collisions(&self.model).is_empty())
            .then_some(crate::SectionId::Shortcuts)
    }

    /// Every warning of the Warnings group with its kind, in the order the page lists them.
    /// `None` when there is nothing to say and no snapshot to say it with.
    pub fn warning_entries(&self) -> Option<Vec<(WarningKind, String)>> {
        let summary = self.model.debug.diagnostic_summary.as_ref();
        let problems = summary.map(|s| {
            s.divergences
                .iter()
                .map(|r| divergence_text(r, &self.localizer))
                .chain(
                    s.missing_operations
                        .iter()
                        .chain(&s.observation_failures)
                        .chain(&s.workspace_layout_warnings)
                        .chain(&s.workspace_assignment_diagnostics)
                        .chain(&s.config_warnings)
                        .map(|r| diagnostic_text(r, &self.localizer)),
                )
                .collect::<Vec<_>>()
        });

        let conflicts: Vec<String> = crate::preferences::sections::shown_collisions(&self.model)
            .into_iter()
            .map(|collision| {
                self.localizer.text_with_pairs(
                    "ui-about-warning-shortcut",
                    &[
                        (
                            "action",
                            crate::preferences::command_label(&collision.command, &self.localizer),
                        ),
                        (
                            "owner",
                            crate::preferences::sections::collision_holder(
                                &self.model.shortcuts,
                                collision,
                            ),
                        ),
                    ],
                )
            })
            .collect();

        let failure = self.model.debug.last_write_failure.as_ref().map(|detail| {
            self.localizer.text_with_pairs(
                "ui-about-warning-save-failed",
                &[("detail", detail.clone())],
            )
        });

        // Saved area rules that cannot act are a problem even with no snapshot.
        let ruleless = area_rules_without_effect(&self.model);
        let area_rules = (ruleless > 0).then(|| {
            let mut args = FluentArgs::new();
            args.set("count", ruleless);
            self.localizer
                .text_with("ui-about-hidden-area-rules", &args)
        });

        use crate::preferences::problems::{Problem, present_problems};
        let active = present_problems(&self.model);
        if active.is_empty()
            && problems.is_none()
            && area_rules.is_none()
            && conflicts.is_empty()
            && failure.is_none()
        {
            return None;
        }

        let mut entries: Vec<(WarningKind, String)> = problems
            .unwrap_or_default()
            .into_iter()
            .chain(area_rules)
            .map(|text| (WarningKind::Problem, text))
            .collect();
        entries.extend(
            conflicts
                .into_iter()
                .map(|text| (WarningKind::Conflict, text)),
        );
        entries.extend(
            active
                .into_iter()
                .filter(|p| matches!(p, Problem::Settings | Problem::Arrangement))
                .map(|p| {
                    (
                        WarningKind::Problem,
                        p.title(&self.model).resolve(&self.localizer),
                    )
                }),
        );
        entries.extend(failure.map(|text| (WarningKind::Failure, text)));
        Some(entries)
    }

    /// The texts of `warning_entries`, kind aside.
    pub fn warning_texts(&self) -> Option<Vec<String>> {
        self.warning_entries()
            .map(|entries| entries.into_iter().map(|(_, text)| text).collect())
    }

    /// Full text report formatted for sharing.
    pub fn report(&self) -> String {
        debug_summary(&self.model, &self.localizer, &self.runtime_facts())
    }
}

/// A text of two sentences as its first and the rest, split at the first full stop (". ", or
/// "。" in Chinese and Japanese); the whole text and `None` when it has one sentence.
pub fn split_sentence(text: &str) -> (&str, Option<&str>) {
    match text.split_once(". ").or_else(|| text.split_once('。')) {
        Some((title, body)) if !body.is_empty() => (title, Some(body)),
        _ => (text, None),
    }
}

/// What a warning of the Warnings group is about.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WarningKind {
    /// A problem of the diagnostic snapshot, or saved rules that cannot act.
    Problem,
    /// A shortcut the display server kept for another owner.
    Conflict,
    /// The last save that failed.
    Failure,
}

/// The command that prints what this system offers, named in the hint of the About page; it is
/// typed as it is, so no catalog translates it.
pub(crate) const DEBUG_INFO_COMMAND: &str = "tessera --debug-info";

/// What the diagnostics page shows about the controls this system leaves out.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HiddenControlsGroup {
    /// The group title.
    pub title: String,
    /// The line under the title.
    pub hint: String,
    /// One row per capability; empty when every control works.
    pub rows: Vec<HiddenControlRow>,
    /// The sentence shown instead of the rows when there are none.
    pub none: String,
}
