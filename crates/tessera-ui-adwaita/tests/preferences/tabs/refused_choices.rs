// SPDX-License-Identifier: GPL-3.0-or-later
use super::support::find_named;
use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_settings::Settings;
use tessera_ui::preferences::{
    LAYOUT_ENTRIES, OVERFLOW_POLICY_OPTIONS, WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use tessera_ui::{PreferencesChange, PreferencesModel, ScopeChoice};

pub(super) use crate::support::looks;

pub(super) use crate::support::settle;

/// The one assignment rule the model lists, sent to `workspace`.
fn assignment(workspace: u32) -> WorkspaceAssignmentRow {
    WorkspaceAssignmentRow {
        enabled: true,
        id: "firefox".to_owned(),
        window_titles: Vec::new(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(workspace),
        ),
    }
}

/// A session on one of two outputs and two workspaces, so the scope rows
/// and the workspace layouts have a choice.
pub(super) fn model() -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
    model.scope = ScopeChoice::Output("DP-1".to_owned());
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = (0..2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Workspace {workspace}"),
            layout: LayoutId::Tall,
        })
        .collect();
    model.workspace_assignment_rows = vec![assignment(0)];

    model
}

/// Every choice row that reports to the session: its anchor, the option
/// the reader picks, and the one change that pick reports.
fn choices(model: &PreferencesModel) -> Vec<(&'static str, u32, PreferencesChange)> {
    let overflow = OVERFLOW_POLICY_OPTIONS
        .iter()
        .position(|policy| *policy == model.general.overflow_policy)
        .map_or(0, |position| (position + 1) % OVERFLOW_POLICY_OPTIONS.len());
    let cycle = if model.layouts.active_cycle.is_empty() {
        vec![model.selected_layout]
    } else {
        model.layouts.active_cycle.clone()
    };
    let layout = cycle
        .iter()
        .find(|id| **id != model.selected_layout)
        .expect("the default cycle has a second layout");
    // The default layout lists the whole catalog, not the cycle.
    let layout_pick = LAYOUT_ENTRIES
        .iter()
        .position(|entry| entry.id == *layout)
        .expect("the layout is in the catalog");
    vec![
        (
            "layouts.overflow-policy",
            u32::try_from(overflow).expect("a small list"),
            PreferencesChange::SetOverflowPolicy(OVERFLOW_POLICY_OPTIONS[overflow]),
        ),
        (
            "layouts.layout",
            u32::try_from(layout_pick).expect("a small list"),
            PreferencesChange::SelectLayout(*layout),
        ),
        (
            "layouts.workspace-layout-0",
            1,
            PreferencesChange::SetWorkspaceLayout {
                workspace: 0,
                layout: LayoutId::Wide,
            },
        ),
        (
            "layouts.workspace-layout-1",
            1,
            PreferencesChange::SetWorkspaceLayout {
                workspace: 1,
                layout: LayoutId::Wide,
            },
        ),
    ]
}

/// The control may report the refused option put back once more after
/// the revert; that report is not a new edit, so the session sees one
/// change per refused pick.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_choice_reports_one_change_in_every_row_and_look() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut failures = Vec::new();
        for (style, look) in looks() {
            let app = crate::support::application(format!(
                "app.tesseratiling.test.refused_choices.{style}"
            ));
            let reported = Rc::new(RefCell::new(Vec::new()));
            crate::support::configure_with_snapshot(&app, Rc::clone(&look), model(), model, {
                let reported = Rc::clone(&reported);
                move |change| {
                    reported.borrow_mut().push(change);
                    Err(tessera_ui::ChangeFailure::Rejected("disk full".to_owned()))
                }
            });
            app.activate_action("preferences", None);
            settle();
            let windows = app.windows();
            assert_eq!(windows.len(), 1, "exactly one preferences window is open");
            let window = windows[0]
                .clone()
                .downcast::<gtk4::ApplicationWindow>()
                .expect("preferences window is an ApplicationWindow");
            tessera_ui_gtk_toolkit::preferences::show_section(
                &window,
                tessera_ui::SectionId::Layouts,
            );
            settle();
            for (anchor, pick, change) in choices(&model()) {
                let choice = find_named(window.upcast_ref(), anchor)
                    .unwrap_or_else(|| panic!("{style}: {anchor} is in the window"));
                let before = choice.property::<u32>("selected");
                reported.borrow_mut().clear();

                choice.set_property("selected", pick);
                settle();

                if *reported.borrow() != [change.clone()] {
                    failures.push(format!(
                        "{style}: {anchor} reported {:?}, not once {change:?}",
                        reported.borrow()
                    ));
                }
                let after = choice.property::<u32>("selected");
                if after != before {
                    failures.push(format!(
                        "{style}: {anchor} shows option {after}, not the confirmed {before}"
                    ));
                }
            }

            for window in app.windows() {
                window.destroy();
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
    })
}
