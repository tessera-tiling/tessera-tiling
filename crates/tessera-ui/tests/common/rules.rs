// SPDX-License-Identifier: GPL-3.0-or-later
//! The fixtures the rules tests share: one builder for a floating rule, one for a
//! workspace assignment, one open window and the rules state over them.

#![allow(dead_code)]

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::{
    FloatingPaneModel, OpenWindowRow, OpenWindows, PreferencesModel, RulesState,
    WorkspaceAssignmentRow,
};

/// One floating rule for `id`, naming the titles it matches.
pub fn bundle(id: &str, titles: &[String], enabled: bool) -> FloatingBundle {
    FloatingBundle {
        bundle_id: id.to_owned(),
        window_titles: titles.to_vec(),
        enabled,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }
}

/// The floating pane that holds `bundles`.
pub fn floating(bundles: Vec<FloatingBundle>) -> FloatingPaneModel {
    FloatingPaneModel {
        applications: bundles,
        ..FloatingPaneModel::new()
    }
}

/// One workspace assignment for `id`, naming the titles it matches.
pub fn assignment(
    id: &str,
    titles: &[String],
    workspace: u32,
    enabled: bool,
) -> WorkspaceAssignmentRow {
    WorkspaceAssignmentRow {
        enabled,
        id: id.to_owned(),
        window_titles: titles.to_vec(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(workspace),
        ),
    }
}

/// A model with one floating rule per `(application, titles)` pair.
pub fn model_of(rules: &[(&str, &[&str])]) -> PreferencesModel {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.floating.applications = rules
        .iter()
        .map(|(app, titles)| {
            bundle(
                app,
                &titles.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>(),
                true,
            )
        })
        .collect();
    model
}

/// A model with one rule that is on, one that is off and one assignment.
pub fn model_with_disabled_rules() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.floating.applications = vec![
        bundle("firefox", &[], true),
        bundle("mail", &["Inbox".to_owned(), "Drafts".to_owned()], false),
    ];
    model.workspace_assignment_rows = vec![assignment("slack", &[], 1, true)];
    model
}

/// One open window of `app`, with the title `title`.
pub fn window(app: &str, title: Option<&str>) -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
        app: app.to_owned(),
        app_name: None,
        instance: String::new(),
        title: title.map(str::to_owned),
        size: None,
        placement: None,
        workspace: None,
    }
}

/// One open window of `app`, with the name the system gives the application.
pub fn named_window(app: &str, name: Option<&str>) -> OpenWindowRow {
    OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
        app: app.to_owned(),
        app_name: name.map(str::to_owned),
        instance: String::new(),
        title: None,
        size: None,
        placement: None,
        workspace: None,
    }
}

/// A rules state over `model`, whose open windows are `windows`.
pub fn rules_over(
    model: PreferencesModel,
    windows: Vec<OpenWindowRow>,
) -> (RulesState, Rc<Localizer>) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let listed = Rc::new(move || OpenWindows::Listed(windows.clone()));
    let state = RulesState::new(model, Rc::clone(&localizer), listed, None);
    (state, localizer)
}
