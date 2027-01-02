// SPDX-License-Identifier: GPL-3.0-or-later
//! The diagnostics of the About page: the state of the session, divergences and warnings.

use super::super::rows::LINE_ROW;
use super::*;

/// The Session group: the button that reads the snapshot again, at the end of the line over the
/// card of the facts the snapshot holds, and under the card what the session says of it.
/// Without a snapshot the card still stands, every fact saying it was not reported.
pub(super) fn diagnostics(
    bindings: &mut Commands,
    page: &NodeId,
    model: &PreferencesModel,
) -> TreeNode {
    let group = headed_section(page, "session", tessera_i18n::ids::UI_SECTION_DEBUG_SUMMARY);
    debug_assert_eq!(group.id, session_id(page));
    let id = group.id.clone();
    let card = id.child("card");
    let summary = model.debug.diagnostic_summary.as_ref();
    let monitors = summary.map(|summary| summary.outputs.join(", "));
    let layout = summary.map(|summary| TextRef::new(layout_message(summary.layout)));
    let windows = summary.map(|summary| {
        TextRef::new(tessera_i18n::ids::UI_DEBUG_SESSION_WINDOWS)
            .arg("count", count(summary.managed_window_count))
    });
    // The three rows stand in every session: the card is drawn before the session
    // reports a snapshot, and a fact it did not report says so instead of vanishing.
    let unknown = || TextRef::new(tessera_i18n::ids::UI_ABOUT_UNKNOWN);
    let rows = [
        stated(
            &card,
            "layout",
            tessera_i18n::ids::UI_DEBUG_SESSION_ROW_LAYOUT,
            layout.unwrap_or_else(unknown),
            None,
        ),
        fact(
            &card,
            "monitors",
            tessera_i18n::ids::UI_SECTION_GENERAL_MONITORS,
            monitors.as_deref().unwrap_or_default(),
        ),
        {
            let mut row = stated(
                &card,
                "windows",
                tessera_i18n::ids::UI_DEBUG_SESSION_ROW_WINDOWS,
                windows.unwrap_or_else(unknown),
                None,
            );
            row.children[0].selectable = summary.is_some();
            row
        },
    ];
    // The button ends where the card under it does: `.list` has no outer margin.
    let refresh = TreeNode::new(id.child("actions"), NodeKind::Group)
        .with_layout(LayoutSpec {
            align: Align::End,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(action_button(
            bindings,
            page,
            Action::Refresh,
            TextRef::new(tessera_i18n::ids::UI_DEBUG_REFRESH),
        ));
    // The snapshot note keeps the page's own size.
    let snapshot = TreeNode::new(id.child("snapshot"), NodeKind::Note)
        .with_text(TextRef::new(diagnostic_snapshot_state(summary).message()))
        .with_layout(LayoutSpec {
            text: Some(Text::Body),
            title_inset: Some(Spacing::HeadingIndent),
            ..LayoutSpec::of(NodeKind::Note)
        });
    group
        .with_child(refresh)
        .with_child(
            ruled_card(
                &id,
                rows.into_iter().map(|mut row| {
                    row.look = Look::FormRow;
                    row
                }),
            )
            .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_SECTION_DEBUG_SUMMARY)),
        )
        .with_child(snapshot)
}

/// The area `id` of a divergence, by its name or its number.
pub(super) fn workspace(id: WorkspaceId) -> TextRef {
    TextRef::new(tessera_i18n::ids::UI_WORKSPACE_NAME).arg(
        "number",
        TextArg::Count(i64::from(id.raw().saturating_add(1))),
    )
}

/// What one order the observation did not satisfy says: the catalog message of its kind, with
/// the window, the application that owns it and how often it was asked for.
pub(super) fn divergence(row: &DivergenceRow) -> TextRef {
    let divergence = &row.divergence;
    let text = TextRef::new(divergence_message(&divergence.kind))
        .arg("window", TextArg::Data(window_code(divergence.window)))
        // The catalog places the application, when the window names one, and words the count.
        .arg("named", TextArg::Data(row.app.is_some().to_string()))
        .arg("app", TextArg::Data(row.app.clone().unwrap_or_default()))
        .arg("attempts", TextArg::Count(i64::from(divergence.attempts)))
        .arg("exhausted", TextArg::Data(divergence.exhausted.to_string()));
    match divergence.kind {
        DivergenceKind::FrameMismatch {
            requested,
            observed,
        } => text
            .arg("requested", TextArg::Data(rect_code(requested)))
            .arg("observed", TextArg::Data(rect_code(observed))),
        DivergenceKind::WrongWorkspace { expected, observed } => text
            .arg("expected", TextArg::Text(workspace(expected)))
            .arg("observed", TextArg::Text(workspace(observed))),
        DivergenceKind::StillMapped | DivergenceKind::Missing => text,
    }
}

/// What one diagnostic the session already mapped to a catalog id says.
pub(super) fn diagnostic(row: &DiagnosticRow) -> TextRef {
    row.args
        .iter()
        .fold(TextRef::new(row.message_id), |text, (name, value)| {
            text.arg(name, TextArg::Data(value.clone()))
        })
}

/// The problems of the snapshot, the orders that diverged first; `None` while the session has
/// reported no snapshot, so "no warnings" is never claimed without one.
pub(super) fn problems(model: &PreferencesModel) -> Option<Vec<TextRef>> {
    let summary = model.debug.diagnostic_summary.as_ref()?;
    Some(
        model
            .stopped
            .then(|| TextRef::new(tessera_i18n::ids::UI_CONFIG_LOST))
            .into_iter()
            .chain(
                model
                    .configuration_fault
                    .as_ref()
                    .map(|f| TextRef::verbatim(format!("{} — {}", f.title, f.reason))),
            )
            .chain(summary.divergences.iter().map(divergence))
            .chain(
                summary
                    .missing_operations
                    .iter()
                    .chain(&summary.observation_failures)
                    .chain(&summary.workspace_layout_warnings)
                    .chain(&summary.workspace_assignment_diagnostics)
                    .chain(&summary.config_warnings)
                    .map(diagnostic),
            )
            .collect(),
    )
}

/// One line of the Warnings card: what happened as the row's title, the words under it and the
/// button that goes with it, each only when the line has it.
pub(super) struct Warning {
    /// The key of the row in its card; the row of the conflicts has the one the button names.
    pub(super) key: String,
    pub(super) title: TextRef,
    pub(super) body: Option<TextRef>,
    /// A fact the session reported, as the words under the title.
    pub(super) detail: Option<String>,
    pub(super) button: Option<(Action, TextRef)>,
}

impl Warning {
    pub(super) fn title(key: impl Into<String>, title: TextRef) -> Self {
        Self {
            key: key.into(),
            title,
            body: None,
            detail: None,
            button: None,
        }
    }

    /// The one accessible line of the row the card publishes: the note joined to the title
    /// with an em dash, and the title alone when the row carries no note.
    pub(super) fn line(&self) -> TextRef {
        match (&self.body, &self.detail) {
            (Some(body), _) => TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_LINE)
                .arg("title", TextArg::Text(self.title.clone()))
                .arg("note", TextArg::Text(body.clone())),
            (None, Some(detail)) if !detail.is_empty() => {
                TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_LINE)
                    .arg("title", TextArg::Text(self.title.clone()))
                    .arg("note", TextArg::Data(detail.clone()))
            }
            _ => self.title.clone(),
        }
    }

    pub(super) fn node(self, bindings: &mut Commands, page: &NodeId, card: &NodeId) -> TreeNode {
        let row = card.keyed("row", self.key);
        let description = row.child("description");
        let body = match (self.body, self.detail) {
            (Some(text), _) => Some(
                TreeNode::new(description, NodeKind::Note)
                    .with_text(text)
                    .with_look(Look::Help)
                    .with_layout(LayoutSpec {
                        wrap_at: Some(Measure::RowDescriptionChars),
                        ..LayoutSpec::of(NodeKind::Note)
                    }),
            ),
            (None, Some(detail)) if !detail.is_empty() => Some(
                TreeNode::new(description, NodeKind::Note)
                    .with_state(NodeState::Text(detail))
                    .with_look(Look::Help)
                    .with_layout(LayoutSpec {
                        wrap_at: Some(Measure::RowDescriptionChars),
                        ..LayoutSpec::of(NodeKind::Note)
                    }),
            ),
            _ => None,
        };
        TreeNode::new(row, NodeKind::ListRow)
            .with_look(Look::FormRow)
            .with_layout(LINE_ROW)
            .with_text(self.title)
            .with_children(body)
            .with_children(
                self.button
                    .map(|(action, text)| action_button(bindings, page, action, text)),
            )
    }
}

/// What the page warns about, as the Warnings group of rows: the problems of the snapshot, the
/// saved area rules that cannot act, how many shortcuts the display server kept (a title and a
/// line, with the way to the Shortcuts page beside them) and the last save that failed. `None`
/// when there is nothing to say and no snapshot to say it with.
pub(super) fn warnings(
    bindings: &mut Commands,
    page: &NodeId,
    model: &PreferencesModel,
) -> Option<TreeNode> {
    let problems = problems(model);
    let ruleless = area_rules_without_effect(model);
    use crate::preferences::problems::{Problem, label, present_problems};
    let active = present_problems(model);
    let failure = model.debug.last_write_failure.as_ref();
    let tray_absent = model
        .general
        .unavailable
        .contains_key(ControlId::ShowTrayIcon.id());
    if problems.is_none() && ruleless == 0 && active.is_empty() && !tray_absent {
        return None;
    }
    let area_rules = (ruleless > 0).then(|| Warning {
        body: Some(TextRef::new(tessera_i18n::ids::UI_ABOUT_AREA_RULES_BODY)),
        ..Warning::title(
            "area-rules",
            TextRef::new(tessera_i18n::ids::UI_ABOUT_AREA_RULES_TITLE)
                .arg("count", count(ruleless)),
        )
    });
    let issues = active.into_iter().map(|problem| {
        let (key, action, button, detail, body) = match problem {
            Problem::Save => (
                "save-failed",
                Action::SaveNow,
                label("ui-problem-retry"),
                failure.cloned(),
                None,
            ),
            Problem::Shortcuts => (
                "conflicts",
                Action::OpenShortcuts,
                TextRef::new(tessera_i18n::ids::UI_BUTTON_DEBUG_OPEN_SHORTCUTS),
                None,
                Some(label("hud-problem-held")),
            ),
            Problem::Settings => (
                "file",
                Action::ViewFile,
                label("ui-problem-file"),
                Some(model.debug.file_warning_rows().join("\n")),
                None,
            ),
            Problem::Arrangement => (
                "arrangement",
                Action::Arrange,
                label("ui-problem-arrange"),
                model.debug.first_arrangement_failure.clone(),
                None,
            ),
        };
        Warning {
            button: Some((action, button)),
            detail,
            body,
            ..Warning::title(key, problem.title(model))
        }
    });
    let tray = tray_absent.then(|| Warning {
        body: Some(TextRef::new(tessera_i18n::ids::UI_TOOLTIP_SHOW_TRAY_ICON)),
        ..Warning::title(
            "tray-absent",
            TextRef::new(tessera_i18n::ids::ERROR_APP_TRAY),
        )
    });
    let mut lines: Vec<Warning> = problems
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(place, text)| Warning::title(format!("problem-{place}"), text))
        .chain(area_rules)
        .chain(issues)
        .chain(tray)
        .collect();
    if lines.is_empty() {
        lines.push(Warning::title(
            "none",
            TextRef::new(tessera_i18n::ids::UI_DEBUG_NO_WARNINGS),
        ));
    }
    let group = headed_section(
        page,
        "warnings",
        tessera_i18n::ids::UI_SECTION_DEBUG_PROBLEMS,
    );
    debug_assert_eq!(group.id, warnings_id(page));
    let card = group.id.child("card");
    let spoken: Vec<TextRef> = lines.iter().map(Warning::line).collect();
    let rows: Vec<TreeNode> = lines
        .into_iter()
        .map(|line| line.node(bindings, page, &card))
        .collect();
    let card = ruled_card(&group.id, rows).with_accessible_name(TextRef::lines(spoken));
    Some(group.with_child(card))
}

/// What the license card says: the license with its copyright line, or its name alone when the
/// license file carries none.
pub(super) fn license_note(state: &AboutState) -> TextRef {
    let license = || TextArg::Data(state.license().to_owned());
    match copyright_line() {
        Some(copyright) => TextRef::new(tessera_i18n::ids::UI_ABOUT_FOLD_LICENSE_NOTE)
            .arg("license", license())
            .arg("copyright", TextArg::Data(copyright)),
        None => {
            TextRef::new(tessera_i18n::ids::UI_LABEL_ABOUT_LICENSE_NAMED).arg("license", license())
        }
    }
}
