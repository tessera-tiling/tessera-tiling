// SPDX-License-Identifier: GPL-3.0-or-later
//! The window rules: what a rule is, how its page lists it, the editor that writes it, the verdict
//! the tester gives and the pickers that choose a window. A provider draws all of it with its own
//! widgets and ask the session for the changes through the pages that hold it.
//!
//! The pure state of the Rules page: what the page asks the window for, the seam it reads the
//! session through, and the rule editor while it is open.

mod condition;
mod editor;
mod picker;
mod row;
mod state;
mod tester;

pub use condition::{RuleCondition, RuleEffect, RuleRowParts, RuleSource};
pub use editor::{RuleEditorPlan, RulePreview, RuleReach};
pub use picker::{
    ClickPickOutcome, OpenWindowRow, OpenWindows, PickStartError, PlacementState, WindowPicker,
    WindowPlacement,
};
pub use row::{
    HeldEntry, MoveOffer, OrderArrow, ReplacePlan, RuleBehavior, RuleEmpty, RuleGroup, RuleLine,
    RuleRow, RulesPaneModel, Segment,
};
pub use state::{RuleAsk, RulesState};
pub use tester::{FloatCause, RuleTester, RuleVerdict, VerdictLine, app_display_name};

use crate::preferences::PreferencesModel;
use crate::preferences::rule_form::RuleForm;
use crate::toolkit::component::{Level, TextRef};
use crate::toolkit::id::NodeId;

/// Reads the session's confirmed model.
pub type RulesSnapshot = Box<dyn Fn() -> PreferencesModel>;

/// What the page asks the window for, beyond a change of the configuration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RulesRequest {
    /// Wait for the reader to click a window: the window calls
    /// `begin_pick` of the page state and answers with its `pick_ended`.
    PickWindow,
}

/// The rule editor while it is open: the form, the rule it rewrites (`None` for a new one)
/// and what its footer and fields say besides.
pub(crate) struct RuleEditor {
    pub(crate) form: RuleForm,
    pub(crate) app_display: Option<String>,
    pub(crate) position: Option<usize>,
    /// The control that opened the editor: the focus goes back to it when the editor closes.
    pub(crate) opener: NodeId,
    pub(crate) error: Option<TextRef>,
    pub(crate) pick: Option<TextRef>,
    /// How the pick says it: a failed pick is a failure, any other is a note.
    pub(crate) pick_level: Level,
    /// Whether a pick by click is running.
    pub(crate) picking: bool,
}

impl RuleEditor {
    pub(crate) const fn new(form: RuleForm, position: Option<usize>, opener: NodeId) -> Self {
        Self {
            form,
            app_display: None,
            position,
            opener,
            error: None,
            pick: None,
            pick_level: Level::Info,
            picking: false,
        }
    }
}

#[cfg(test)]
mod test_support {
    use std::rc::Rc;

    use tessera_core::model::ApplicationIdentity;
    use tessera_i18n::Localizer;
    use tessera_settings::FloatingBundle;

    use crate::preferences::*;

    pub(super) fn state_over(
        model: PreferencesModel,
        localizer: &Rc<Localizer>,
        windows: Vec<OpenWindowRow>,
    ) -> RulesState {
        RulesState::new(
            model,
            Rc::clone(localizer),
            Rc::new(move || OpenWindows::Listed(windows.clone())),
            None,
        )
    }

    pub(super) fn firefox() -> OpenWindowRow {
        OpenWindowRow {
            identity: ApplicationIdentity::from_wm_class("org.mozilla.firefox"),
            app_name: None,
            size: None,
            app: "org.mozilla.firefox".to_owned(),
            instance: "navigator".to_owned(),
            title: Some("Mozilla Firefox".to_owned()),
            placement: None,
            workspace: None,
        }
    }

    /// Two area rules (Firefox, Slack) and one exception (Calculator), with areas available.
    pub(super) fn model(localizer: &Localizer) -> PreferencesModel {
        let mut model = PreferencesModel::new(localizer);
        model.floating.applications = vec![FloatingBundle {
            bundle_id: "org.gnome.Calculator".to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }];
        model.workspace_assignment_rows = ["org.mozilla.firefox", "org.slack.Slack"]
            .iter()
            .enumerate()
            .map(|(index, id)| WorkspaceAssignmentRow {
                id: (*id).to_owned(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(u32::try_from(index).unwrap_or(0)),
                ),
                enabled: true,
            })
            .collect();
        model.general.workspace_assignments_unsupported = None;
        model
    }

    pub(super) fn english() -> Rc<Localizer> {
        Rc::new(Localizer::with_locale("en"))
    }
}
