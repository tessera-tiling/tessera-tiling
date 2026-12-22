// SPDX-License-Identifier: GPL-3.0-or-later
//! What the About page says about what its buttons did: the line under the page after a copy or
//! a refresh. The state decides the message, whether it is a failure and whether it shows; a
//! library draws the line and keeps no message of its own.

use std::rc::Rc;

use tessera_i18n::Localizer;

use super::about::{self, Action};
use super::dialogs::DialogRequest;
use super::driver::{PageEffect, PreferencesPage};
use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::preferences::{AboutState, ChangeFailure, PreferencesChange, PreferencesModel};
use crate::toolkit::component::{TextArg, TextRef, Tree};
use crate::toolkit::id::NodeId;
use crate::toolkit::input::CopyRequest;
use crate::view_model::SettingsRequest;

/// How a copy to the clipboard ended.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    Done,
    /// The system refused; the text is its reason.
    Failed(String),
}

/// The words of the line: a catalog message, or the reason the system gave.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StatusMessage {
    Catalog(tessera_i18n::Message),
    Reported(String),
}

/// The line the page shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StatusLine {
    pub message: StatusMessage,
    pub failure: bool,
}

impl StatusLine {
    fn text(&self) -> TextRef {
        match &self.message {
            StatusMessage::Catalog(id) => TextRef::new(*id),
            StatusMessage::Reported(reason) => TextRef::verbatim(reason.clone()),
        }
    }
}

/// The state of the line: nothing until a button of the page acts.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AboutStatus {
    line: Option<StatusLine>,
}

impl AboutStatus {
    /// The line to show, `None` while the page has nothing to say.
    pub const fn line(&self) -> Option<&StatusLine> {
        self.line.as_ref()
    }

    /// The copy `action` (the version or the report) ended with `outcome`. Any other action
    /// copies nothing and leaves the line as it is.
    pub fn copied(&mut self, action: Action, outcome: Outcome) {
        let confirmed = match action {
            Action::Copy => tessera_i18n::ids::UI_ABOUT_COPY_CONFIRMED,
            Action::CopyReport => tessera_i18n::ids::UI_DEBUG_COPY_CONFIRMED,
            _ => return,
        };
        self.line = Some(match outcome {
            Outcome::Done => StatusLine {
                message: StatusMessage::Catalog(confirmed),
                failure: false,
            },
            Outcome::Failed(reason) => StatusLine {
                message: StatusMessage::Reported(reason),
                failure: true,
            },
        });
    }

    /// The snapshot was read again; `known` tells whether the session holds one.
    pub fn refreshed(&mut self, known: bool) {
        let (id, failure) = if known {
            (tessera_i18n::ids::UI_DEBUG_REFRESHED, false)
        } else {
            (tessera_i18n::ids::UI_DEBUG_SNAPSHOT_MISSING, true)
        };
        self.line = Some(StatusLine {
            message: StatusMessage::Catalog(id),
            failure,
        });
    }

    /// The line goes away.
    pub fn clear(&mut self) {
        self.line = None;
    }
}

/// Toolkit-neutral state machine for the About page, owning [`AboutState`],
/// [`AboutStatus`], and the declared [`Tree`].
pub struct AboutPageState {
    parent: NodeId,
    state: AboutState,
    status: AboutStatus,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    tree: Tree,
    bindings: super::bindings::Bindings<about::Message>,
    /// The copy the clipboard has not answered yet: the version or the report.
    copying: Option<Action>,
    /// What the last input made the status line say, for assistive technology.
    said: Option<TextRef>,
}

impl AboutPageState {
    /// Builds the About page state under `parent` using `snapshot` and `localizer`.
    #[must_use]
    pub fn new(
        parent: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        localizer: Rc<Localizer>,
    ) -> Self {
        let model = snapshot();
        let state = AboutState::new(model.clone(), localizer);
        let status = AboutStatus::default();
        let mut bindings = Default::default();
        let tree = Self::build_tree(&mut bindings, &parent, &state, &model, &status);
        Self {
            parent,
            state,
            status,
            snapshot,
            bindings,
            tree,
            copying: None,
            said: None,
        }
    }

    /// The status line as words, kept for assistive technology.
    fn say_status(&mut self) {
        self.said = self.status.line().map(StatusLine::text);
    }

    fn build_tree(
        bindings: &mut super::bindings::Bindings<about::Message>,
        parent: &NodeId,
        state: &AboutState,
        model: &PreferencesModel,
        status: &AboutStatus,
    ) -> Tree {
        bindings.0.clear();
        let page = about::build(parent, state, model, bindings);
        let line = about::status_node(&page.id, status);
        Tree::new(page.with_children(line)).expect("valid about page tree")
    }

    fn rebuild(&mut self, model: &PreferencesModel) {
        self.tree = Self::build_tree(
            &mut self.bindings,
            &self.parent,
            &self.state,
            model,
            &self.status,
        );
    }

    /// Current declared node tree for the About page.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.tree
    }

    /// Current status line state.
    #[must_use]
    pub const fn status(&self) -> &AboutStatus {
        &self.status
    }

    /// Inner [`AboutState`] model.
    #[must_use]
    pub const fn inner(&self) -> &AboutState {
        &self.state
    }

    /// Records the outcome of a copy action and rebuilds the tree.
    pub fn record_copy(&mut self, action: Action, outcome: Outcome) {
        self.status.copied(action, outcome);
        let model = (self.snapshot)();
        self.rebuild(&model);
    }

    /// Records a diagnostic refresh outcome and rebuilds the tree.
    pub fn record_refresh(&mut self, known: bool) {
        self.status.refreshed(known);
        let model = (self.snapshot)();
        self.rebuild(&model);
    }

    /// Updates the localizer and rebuilds the tree.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.state.set_localizer(localizer);
        let model = (self.snapshot)();
        self.rebuild(&model);
    }

    /// Refreshes from the session snapshot and rebuilds the tree.
    pub fn session_changed(&mut self) {
        let model = (self.snapshot)();
        self.state.session_changed(model.clone());
        self.rebuild(&model);
    }
}

impl PreferencesPage for AboutPageState {
    fn section(&self) -> SectionId {
        SectionId::About
    }

    fn tree(&self) -> &Tree {
        &self.tree
    }

    fn try_handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.bindings
            .0
            .contains_key(node)
            .then(|| self.handle_event(node, input))
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        self.said = None;
        let Some(message) = self.bindings.0.get(node).copied() else {
            return Vec::new();
        };
        match message {
            about::Message::Setting => {
                // A setting the page shows (the debug information switch) sends its change.
                let model = (self.snapshot)();
                self.tree
                    .nodes()
                    .find(|target| &target.id == node)
                    .and_then(|target| {
                        crate::toolkit::input::control_change(
                            target,
                            input,
                            &model,
                            &model.localizer(),
                        )
                    })
                    .and_then(Result::ok)
                    .map(|change| vec![PageEffect::Submit(change)])
                    .unwrap_or_default()
            }
            about::Message::Fold(open) => {
                if input != Edit::Press {
                    return Vec::new();
                }
                self.state.folds.toggle(node, open);
                let model = (self.snapshot)();
                self.rebuild(&model);
                vec![PageEffect::Realize]
            }
            about::Message::Button(action) => {
                if input != Edit::Press {
                    return Vec::new();
                }
                match action {
                    Action::Install | Action::Remove => {
                        if self.state.integration_running() {
                            return Vec::new();
                        }
                        let Some(action) = action.integration() else {
                            return Vec::new();
                        };
                        let model = (self.snapshot)();
                        let Some(status) = model
                            .debug
                            .integration
                            .as_ref()
                            .map(|handle| handle.status())
                        else {
                            return Vec::new();
                        };
                        if !status.state.actions().contains(&action) {
                            return Vec::new();
                        }
                        vec![PageEffect::Ask(DialogRequest::Consent {
                            action,
                            status: status.clone(),
                        })]
                    }
                    Action::OpenShortcuts => vec![PageEffect::ShowShortcutConflicts],
                    Action::Copy => {
                        self.copying = Some(Action::Copy);
                        vec![PageEffect::Copy(CopyRequest {
                            text: self.state.copy_text(),
                            confirmation: tessera_i18n::ids::UI_ABOUT_COPY_CONFIRMED,
                        })]
                    }
                    Action::CopyReport => {
                        self.copying = Some(Action::CopyReport);
                        vec![PageEffect::AboutAction(Action::CopyReport)]
                    }
                    Action::Refresh => {
                        Self::session_changed(self);
                        let known = (self.snapshot)().debug.diagnostic_summary.is_some();
                        self.record_refresh(known);
                        self.say_status();
                        vec![PageEffect::Realize]
                    }
                    Action::ResetLayouts
                    | Action::Relaunch
                    | Action::Quit
                    | Action::ViewLicense
                    | Action::ThirdPartyLicenses => vec![PageEffect::AboutAction(action)],
                }
            }
        }
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        vec![PageEffect::PassEscape]
    }

    fn reveal(&mut self, anchor: &str) -> Vec<PageEffect> {
        let parent = self.parent.clone();
        let model = (self.snapshot)();
        let opened = self.state.reveal(&mut self.tree, anchor, |state| {
            Some(Self::build_tree(
                &mut self.bindings,
                &parent,
                state,
                &model,
                &self.status,
            ))
        });
        if opened {
            vec![PageEffect::Realize]
        } else {
            Vec::new()
        }
    }

    fn announcement(&self) -> Option<TextRef> {
        self.said.clone()
    }

    fn copied(&mut self, outcome: Result<(), String>) -> Vec<PageEffect> {
        let Some(action) = self.copying.take() else {
            return Vec::new();
        };
        self.record_copy(
            action,
            outcome.map_or_else(Outcome::Failed, |()| Outcome::Done),
        );
        self.say_status();
        vec![PageEffect::Realize]
    }

    fn target_opened(&mut self, outcome: Result<(), crate::OpenError>) -> Vec<PageEffect> {
        let failure = outcome.err().map(|error| {
            TextRef::new(tessera_i18n::ids::ERROR_UI_LICENSE_OPEN_FAILED)
                .arg("reason", TextArg::Data(error.to_string()))
        });
        if self.state.license_failure == failure {
            return Vec::new();
        }
        self.state.license_failure = failure;
        PreferencesPage::session_changed(self)
    }

    fn integration_started(&mut self) -> Vec<PageEffect> {
        self.state.integration_started();
        PreferencesPage::session_changed(self)
    }

    fn integration_finished(&mut self, result: &crate::IntegrationResult) -> Vec<PageEffect> {
        self.state.integration_finished(result);
        PreferencesPage::session_changed(self)
    }

    /// The switch shows what the session has now: the new value, or the old one after a refusal.
    fn change_answered(
        &mut self,
        _change: &PreferencesChange,
        _outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        PreferencesPage::session_changed(self)
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        Self::session_changed(self);
        vec![PageEffect::Realize]
    }
}

/// The handlers of [`AboutState`] addressed by node: the page owns the ids of its folds and
/// buttons, so it resolves the node before the state acts on it.
impl AboutState {
    /// The fold `node` was pressed: it opens or closes, and the page is drawn again. `false`
    /// when the node names no fold of the page.
    pub fn toggle_fold(&mut self, page: &NodeId, node: &NodeId) -> bool {
        super::about::toggle_fold(&mut self.folds, page, node)
    }

    /// What the reader did to the node `node` of the page `page`. A press on a button of the
    /// integration group asks the window for the consent question
    /// ([`SettingsRequest::Consent`]); every other node of the page changes nothing.
    pub fn on_event(
        &mut self,
        page: &NodeId,
        node: &NodeId,
        input: Edit,
    ) -> Option<SettingsRequest> {
        if input != Edit::Press {
            return None;
        }
        self.ask_consent(super::about::action_of(page, node)?.integration()?)
    }
}
