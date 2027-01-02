// SPDX-License-Identifier: GPL-3.0-or-later
//! What the About page says about what its buttons did: the line under the page after a copy or
//! a refresh. The state decides the message, whether it is a failure and whether it shows; a
//! library draws the line and keeps no message of its own.

use std::rc::Rc;

use tessera_i18n::Localizer;

use super::about::{self, Action};
use super::awaiting::Awaiting;
use super::dialogs::DialogRequest;
use super::driver::{PageEffect, PreferencesPage};
use super::unsaved::UnsavedInputs;
use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::preferences::{AboutState, ChangeFailure, PreferencesChange, PreferencesModel};
use crate::toolkit::component::{TextRef, Tree};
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
    /// The model as the session last held it.
    saved: PreferencesModel,
    awaiting: Awaiting<Self>,
    /// The settings of the page the session could not write.
    unsaved: UnsavedInputs,
    tree: Tree,
    bindings: super::state::Bindings<about::Message>,
    /// The copy the clipboard has not answered yet: the version or the report.
    copying: Option<Action>,
    /// The reader asked from the sheet of the ignored settings to read the file again.
    reading_sheet: bool,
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
            saved: model,
            awaiting: Awaiting::default(),
            unsaved: UnsavedInputs::default(),
            bindings,
            tree,
            copying: None,
            reading_sheet: false,
            said: None,
        }
    }

    /// The model the page draws: the session's own with the values it could not write.
    fn shown(&self) -> PreferencesModel {
        let mut model = (self.snapshot)();
        self.unsaved.apply(&mut model);
        model
    }

    /// The status line as words, kept for assistive technology.
    fn say_status(&mut self) {
        self.said = self.status.line().map(StatusLine::text);
    }

    fn build_tree(
        bindings: &mut super::state::Bindings<about::Message>,
        parent: &NodeId,
        state: &AboutState,
        model: &PreferencesModel,
        status: &AboutStatus,
    ) -> Tree {
        bindings.0.clear();
        let page = about::build(parent, state, model, bindings);
        let line = about::status_node(&page.id, status);
        Tree::of(page.with_children(line))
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

    /// Records the outcome of a copy action and rebuilds the tree.
    pub fn record_copy(&mut self, action: Action, outcome: Outcome) {
        self.status.copied(action, outcome);
        let model = self.shown();
        self.rebuild(&model);
    }

    /// Updates the localizer and rebuilds the tree.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.state.set_localizer(localizer);
        let model = self.shown();
        self.rebuild(&model);
    }

    /// Refreshes from the session snapshot and rebuilds the tree.
    pub fn session_changed(&mut self) {
        let saved = (self.snapshot)();
        let model = self.unsaved.refresh(&mut self.saved, saved);
        self.state.session_changed(model.clone());
        self.rebuild(&model);
    }

    /// The switch shows what the session has now: the new value, the old one after a refusal, or
    /// the value the session could not write.
    fn settle(
        &mut self,
        change: &PreferencesChange,
        node: &NodeId,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        self.unsaved.answered(node, change, outcome);
        PreferencesPage::session_changed(self)
    }
}

impl PreferencesPage for AboutPageState {
    fn section(&self) -> SectionId {
        SectionId::About
    }

    fn retext(&mut self, localizer: &Rc<Localizer>) -> bool {
        self.set_localizer(Rc::clone(localizer));
        true
    }

    fn tree(&self) -> &Tree {
        &self.tree
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        self.said = None;
        let message = self.bindings.0.get(node).copied()?;
        Some(match message {
            about::Message::Setting => {
                // A setting the page shows (the debug information switch) sends its change.
                let model = self.shown();
                let change = self
                    .tree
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
                    .and_then(Result::ok);
                change
                    .map(|change| {
                        let (asked, node) = (change.clone(), node.clone());
                        self.awaiting.ask(change, move |page, outcome| {
                            page.settle(&asked, &node, &outcome)
                        })
                    })
                    .into_iter()
                    .collect()
            }
            about::Message::Fold(open) => {
                if input != Edit::Press {
                    return Some(Vec::new());
                }
                self.state.folds.toggle(node, open);
                let model = self.shown();
                self.rebuild(&model);
                vec![PageEffect::Realize]
            }
            about::Message::Button(action) => {
                if input != Edit::Press {
                    return Some(Vec::new());
                }
                match action {
                    Action::Install | Action::Remove => {
                        let Some(action) = action.integration() else {
                            return Some(Vec::new());
                        };
                        self.state.change.ask(&(self.snapshot)(), action)
                    }
                    Action::NewVersionNotes => (self.snapshot)()
                        .general
                        .updates
                        .url()
                        .map(|url| PageEffect::Open(crate::OpenTarget::Url(url)))
                        .into_iter()
                        .collect(),
                    Action::SaveNow => vec![PageEffect::Submit(PreferencesChange::SaveNow)],
                    Action::Arrange => {
                        vec![PageEffect::Submit(PreferencesChange::ReevaluateWindows)]
                    }
                    Action::OpenLog => vec![PageEffect::Submit(PreferencesChange::OpenLogFolder)],
                    Action::ViewFile => vec![PageEffect::Ask(DialogRequest::FileWarnings(
                        (self.snapshot)().debug.file_warning_rows(),
                    ))],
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
                        vec![PageEffect::Submit(PreferencesChange::ReloadConfiguration)]
                    }
                    Action::ResetLayouts
                    | Action::Relaunch
                    | Action::Quit
                    | Action::ViewLicense
                    | Action::ThirdPartyLicenses => vec![PageEffect::AboutAction(action)],
                }
            }
        })
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        vec![PageEffect::PassEscape]
    }

    fn reveal(&mut self, anchor: &str) -> Vec<PageEffect> {
        let parent = self.parent.clone();
        let model = self.shown();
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
        let failure = outcome
            .err()
            .map(crate::preferences::window_actions::license_open_failure);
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

    fn integration_finished(
        &mut self,
        action: crate::IntegrationAction,
        result: &crate::IntegrationResult,
    ) -> Vec<PageEffect> {
        self.state.integration_finished(action, result);
        PreferencesPage::session_changed(self)
    }

    fn question_answered(&mut self, answer: &super::dialogs::DialogResult) -> Vec<PageEffect> {
        self.reading_sheet = matches!(
            answer,
            super::dialogs::DialogResult::Submit(PreferencesChange::ReloadConfiguration)
        );
        Vec::new()
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if let Some(then) = self.awaiting.answered(change) {
            return then(self, outcome.clone());
        }
        if let Some(node) = self.unsaved.retried(change) {
            return self.settle(change, &node, outcome);
        }
        let ok = outcome.is_ok();
        let message = match change {
            PreferencesChange::SaveNow => Some(if ok {
                "ui-problem-saved"
            } else {
                "ui-problem-failed"
            }),
            PreferencesChange::ReevaluateWindows if ok => Some("ui-problem-arranged"),
            PreferencesChange::ReloadConfiguration => {
                self.status.clear();
                if ok {
                    self.status
                        .refreshed((self.snapshot)().debug.diagnostic_summary.is_some());
                }
                None
            }
            _ => None,
        };
        if let Some(id) = message {
            self.status.line = Some(StatusLine {
                message: StatusMessage::Catalog(tessera_i18n::Message::from_bundle(id)),
                failure: !ok,
            });
        }
        let mut effects = PreferencesPage::session_changed(self);
        if matches!(change, PreferencesChange::ReloadConfiguration)
            && std::mem::take(&mut self.reading_sheet)
        {
            let remaining = (self.snapshot)().debug.file_warning_rows();
            if !remaining.is_empty() {
                self.status.clear();
                effects.push(PageEffect::Ask(DialogRequest::FileWarnings(remaining)));
            } else if ok {
                self.status.line = Some(StatusLine {
                    message: StatusMessage::Catalog(tessera_i18n::Message::from_bundle(
                        "ui-problem-read",
                    )),
                    failure: false,
                });
            }
            Self::session_changed(self);
        }
        if message.is_some() || ok && matches!(change, PreferencesChange::ReloadConfiguration) {
            self.say_status();
        }
        effects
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

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::integration::{
        IntegrationAction, IntegrationError, IntegrationFault, IntegrationHandle,
        IntegrationOutcome, IntegrationState,
    };
    use crate::toolkit::id::Surface;

    use crate::integration::{
        Confirmed, IntegrationProvider, IntegrationResult, IntegrationStatus,
    };
    use crate::preferences::pages::integration;
    use crate::toolkit::component::{Level, NodeState};
    use std::sync::Arc;

    struct Probe(IntegrationState);

    impl IntegrationProvider for Probe {
        fn status(&self) -> IntegrationStatus {
            IntegrationStatus {
                state: self.0.clone(),
                ..IntegrationStatus::unreachable()
            }
        }

        fn apply(&self, _: Confirmed) -> IntegrationResult {
            unreachable!("the test delivers the result directly")
        }
    }

    #[test]
    fn integration_failure_disappears_only_for_an_install_that_connects_or_waits_for_the_login() {
        let parent = NodeId::root(Surface::Preferences);
        let localizer = Rc::new(Localizer::with_locale("en"));
        let model = PreferencesModel::new(&localizer);
        let state = Rc::new(std::cell::RefCell::new(IntegrationState::Installed));
        let current = Rc::clone(&state);
        let panes = Rc::new(std::cell::Cell::new(1));
        let other_value = Rc::clone(&panes);
        let snapshot = Rc::new(move || {
            let mut model = model.clone();
            model.main_pane_count = other_value.get();
            model.debug.integration = Some(IntegrationHandle::new(Arc::new(Probe(
                current.borrow().clone(),
            ))));
            model
        });
        let mut page = AboutPageState::new(parent, snapshot, localizer);
        let id = integration::result_id(&page.tree().root().id);
        let failure = Err(IntegrationError {
            fault: IntegrationFault::Files,
            detail: "read only".into(),
        });
        let assert_reason = |page: &AboutPageState| {
            let note = page.tree().get(&id).expect("the failure is visible");
            assert_eq!(note.level, Level::Failure);
            assert!(matches!(&note.state, NodeState::Text(text) if text.contains("read only")));
        };
        for result in [
            failure.clone(),
            Ok(IntegrationOutcome::NotEnabled("read only".into())),
        ] {
            for settled in [IntegrationState::Connected, IntegrationState::NextLogin] {
                *state.borrow_mut() = IntegrationState::Installed;
                page.session_changed();
                page.integration_started();
                page.integration_finished(IntegrationAction::Install, &result);
                panes.set(panes.get() + 1);
                page.session_changed();
                assert_reason(&page);
                *state.borrow_mut() = settled;
                page.session_changed();
                assert!(page.tree().get(&id).is_none());
                panes.set(panes.get() + 1);
                page.session_changed();
                assert!(page.tree().get(&id).is_none());
                *state.borrow_mut() = IntegrationState::Installed;
                page.session_changed();
                assert!(page.tree().get(&id).is_none());
            }
        }
        *state.borrow_mut() = IntegrationState::Connected;
        page.session_changed();
        page.integration_started();
        page.integration_finished(IntegrationAction::Remove, &failure);
        page.session_changed();
        assert_reason(&page);
    }

    #[test]
    fn integration_failure_already_resolved_does_not_return_after_disconnect() {
        use crate::preferences::OpenWindows;
        use crate::preferences::pages::areas_state::AreasPageState;
        let parent = NodeId::root(Surface::Preferences);
        let localizer = Rc::new(Localizer::with_locale("en"));
        let snapshot = |state| {
            let mut model = PreferencesModel::new(&localizer);
            model.debug.integration = Some(IntegrationHandle::new(Arc::new(Probe(state))));
            model
        };
        for state in [IntegrationState::Connected, IntegrationState::NextLogin] {
            let settled = snapshot(state);
            let mut about = AboutState::new(settled.clone(), localizer.clone());
            let mut areas = AreasPageState::new(
                parent.clone(),
                Box::new(move || (settled.clone(), OpenWindows::Listed(Vec::new()))),
            );
            let failure = Ok(IntegrationOutcome::NotEnabled("late".into()));
            about.integration_started();
            about.integration_finished(IntegrationAction::Install, &failure);
            about.session_changed(snapshot(IntegrationState::Installed));
            assert!(about.integration().outcome.is_none());
            areas.integration_started();
            areas.integration_finished(IntegrationAction::Install, &failure);
            assert!(matches!(
                areas.change.feedback,
                crate::view_model::IntegrationFeedback::Idle
            ));
        }
    }
}
