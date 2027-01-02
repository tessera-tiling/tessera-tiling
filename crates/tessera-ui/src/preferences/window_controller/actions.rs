// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reader asks the controller for: edits, questions, copies, runs and links.

use super::*;
use crate::preferences::navigation::{search_clear_node, search_node};

impl WindowController {
    pub(super) fn edit(&mut self, node: &NodeId, edit: Edit, host: &mut dyn WindowHost) {
        if edit == Edit::Press && self.history_press(node, host) {
            return;
        }
        let field = search_node();
        if edit == Edit::Press
            && (*node == search_clear_node() || *node == field.child("popup").child("clear"))
        {
            self.search.clear();
            host.apply(WindowCommand::ClearSearch);
            host.apply(WindowCommand::Render);
            self.focus = Some(field.clone());
            host.apply(WindowCommand::Focus(field));
            return;
        }
        if self.shell.on_edit(node, edit.clone()) {
            self.show_current(host);
            return;
        }
        if let Some(dialogs) = &mut self.dialogs
            && dialogs.owns(node)
        {
            let result = dialogs.on_event(node, edit);

            match result {
                DialogResult::Unchanged => {
                    host.apply(WindowCommand::Render);
                }
                result => self.answered(result, true, host),
            }
            return;
        }
        if let (Some(ControlId::Tiling), None, Edit::Toggle(on)) = (
            node.key("row").and_then(ControlId::parse),
            node.key("page"),
            &edit,
        ) {
            // The header's organization switch belongs to the window, not to a page.
            self.dispatch(
                WindowInput::Submit(PreferencesChange::SetTilingEnabled(*on)),
                host,
            );
            return;
        }
        let notice = self.notices.borrow_mut().on_event(node, edit.clone());
        if let Some(request) = notice {
            self.notice(request, host);
            return;
        }
        if edit == Edit::Press
            && let Some(section) = self
                .page()
                .and_then(|page| page.tree().get(node))
                .and_then(|target| target.opens)
        {
            self.navigate(section, host);
            return;
        }
        let Some(page) = self.page.as_mut() else {
            return;
        };
        let Some(effects) = page.handle_event(node, edit) else {
            tracing::warn!(?node, "Preferences input has no bound message");
            return;
        };
        self.editing = Some(node.clone());
        self.run(effects, host);
        self.editing = None;
        self.page_feedback(host);
    }

    pub(super) fn move_item(
        &mut self,
        from: usize,
        to: usize,
        by_key: bool,
        host: &mut dyn WindowHost,
    ) {
        if self.question().is_some() || self.page().is_none_or(|page| page.dialog().is_some()) {
            return;
        }
        let effects = self.with_page(|page| {
            if by_key {
                page.move_item_by_key(from, to)
            } else {
                page.move_item(from, to)
            }
        });
        self.run(effects, host);
        self.page_feedback(host);
    }

    /// What the page says and where the focus goes after an input.
    pub(super) fn page_feedback(&mut self, host: &mut dyn WindowHost) {
        let Some(page) = &self.page else {
            return;
        };
        let (said, focus) = (page.announcement(), page.focus_return());
        if let Some(text) = said {
            host.apply(WindowCommand::Announce(text));
        }
        if let Some(node) = focus {
            self.focus = Some(node.clone());
            host.apply(WindowCommand::Focus(node));
        }
    }

    /// A button of the notices was pressed.
    pub(super) fn notice(&mut self, request: NoticesRequest, host: &mut dyn WindowHost) {
        match request {
            NoticesRequest::Resend(changes) => {
                self.resend = changes.into();
                self.resend_next(host);
            }
            NoticesRequest::AskPermission => host.apply(WindowCommand::AskPermission),
        }
    }

    /// Asks the next change of the band again, once nothing waits for an answer: an answer can end
    /// a later change, which names a rule by its place.
    pub(super) fn resend_next(&mut self, host: &mut dyn WindowHost) {
        while self.waiting.is_empty()
            && let Some(change) = self.resend.pop_front()
        {
            let current = self.notices.borrow_mut().still_failed(&change);
            if let Some(change) = current {
                self.retry_history(change, host);
            }
        }
    }

    pub(super) fn escape(&mut self, host: &mut dyn WindowHost) {
        if !self.questions.is_empty() {
            self.dismiss_dialog();
            self.answered(DialogResult::Closed, true, host);
            return;
        }
        if let Some(page) = &mut self.page {
            let effects = page.handle_escape();
            if !effects.contains(&PageEffect::PassEscape) {
                self.run(effects, host);
                self.page_feedback(host);
                return;
            }
        }
        if !self.search.is_empty() {
            self.search.clear();
            host.apply(WindowCommand::ClearSearch);
            host.apply(WindowCommand::Render);
        } else {
            host.apply(WindowCommand::Close);
            self.closed();
        }
    }

    pub(super) fn ask(
        &mut self,
        request: DialogRequest,
        focus_return: Option<NodeId>,
        host: &mut dyn WindowHost,
    ) {
        self.questions.push_back((request.clone(), focus_return));
        if self.questions.len() == 1 {
            self.phase.sheet_opened();
            self.open_question(request, host);
        }
    }

    pub(super) fn open_question(&mut self, request: DialogRequest, host: &mut dyn WindowHost) {
        if let Some(dialogs) = &mut self.dialogs
            && dialogs.open(request.clone()).is_err()
        {
            self.answered(DialogResult::Closed, false, host);
            return;
        }
        host.apply(WindowCommand::OpenQuestion(request));
    }

    /// The open question ended with `result`: the toolkit closes it unless it already did
    /// (`close`), the page hears it, focus returns, the next question opens, and a held
    /// language change runs.
    pub(super) fn answered(
        &mut self,
        result: DialogResult,
        close: bool,
        host: &mut dyn WindowHost,
    ) {
        let Some((_, focus_return)) = self.questions.pop_front() else {
            return;
        };
        let effects = self.with_page(|page| page.question_answered(&result));
        match result {
            DialogResult::RestorePage => self.begin_restore(host),
            DialogResult::Run(confirmed) => {
                self.pending_integration = Some(confirmed.action());
                host.apply(WindowCommand::RunIntegration(confirmed));
            }
            DialogResult::Submit(change) => {
                // The restore notice waits for the answer of the session.
                if !matches!(change, PreferencesChange::ReloadConfiguration) {
                    self.restoring = Some(change.clone());
                }
                self.dispatch(WindowInput::Submit(change), host);
            }
            _ => {}
        }
        if close {
            host.apply(WindowCommand::CloseQuestion);
        }
        self.run(effects, host);
        if let Some(node) = focus_return {
            self.focus = Some(node.clone());
            host.apply(WindowCommand::Focus(node));
        }
        if let Some((next, _)) = self.questions.front().cloned() {
            self.open_question(next, host);
            return;
        }
        self.phase.sheet_closed();
        if std::mem::take(&mut self.retext_pending) {
            self.retext(host);
        }
    }

    pub(super) fn copy(&mut self, request: CopyRequest, host: &mut dyn WindowHost) {
        host.apply(WindowCommand::Copy(request.text.clone()));
        self.copying = Some(Copying::Text(request));
    }

    /// Whether `change` comes from a number field that was left with the value the session already
    /// holds: there is nothing to save. A change that still waits for its answer, or one that
    /// failed, can replace that value later, so then the session is asked.
    fn number_is_in_force(&self, change: &PreferencesChange) -> bool {
        let number = self.editing.as_ref().is_some_and(|node| {
            self.page()
                .and_then(|page| page.tree().get(node))
                .is_some_and(|node| node.kind == NodeKind::Number)
        });
        number
            && self.waiting.is_empty()
            && self.expired.is_empty()
            && !self.notices.borrow().holds_failure_of(change)
            && self
                .snapshot()
                .is_some_and(|model| values::in_force(change, &model, &model))
    }

    /// Carries out what the page asked for.
    pub(super) fn run(&mut self, effects: Vec<PageEffect>, host: &mut dyn WindowHost) {
        let mut rendered = false;
        for effect in effects {
            match effect {
                PageEffect::Realize => {
                    if !std::mem::replace(&mut rendered, true) {
                        host.apply(WindowCommand::Render);
                    }
                }
                PageEffect::RefreshControl(node) => host.apply(WindowCommand::Refresh(node)),
                PageEffect::ShowError(message) => self
                    .notices
                    .borrow_mut()
                    .say(Level::Failure, TextRef::verbatim(message)),
                PageEffect::CloseDialog | PageEffect::PassEscape => {}
                PageEffect::Navigate(section) => self.navigate(section, host),
                PageEffect::ShowShortcutConflicts => {
                    self.navigate(SectionId::Shortcuts, host);
                    let effects = self.with_page(|page| page.show_conflicts());
                    self.run(effects, host);
                }
                PageEffect::AboutAction(action) => self.about(action, host),
                PageEffect::Settings(request) => self.settings(request, host),
                PageEffect::Areas(AreasRequest::CreateRule { app, title }) => {
                    self.navigate(SectionId::Rules, host);
                    let effects = self.with_page(|page| page.draft_rule(&app, &title));
                    self.run(effects, host);
                }
                PageEffect::Rules(RulesRequest::PickWindow) => {
                    let inbox = self.inbox.clone();
                    let done: Box<dyn FnOnce(ClickPickOutcome)> = Box::new(move |outcome| {
                        if let Some(inbox) = inbox {
                            inbox(WindowInput::PickEnded(outcome));
                        }
                    });
                    let effects = self.with_page(|page| page.begin_pick(done));
                    self.run(effects, host);
                }
                PageEffect::Open(target) => self.open_page_target(target, host),
                PageEffect::ChooseFolder { action, initial } => {
                    if self.pending_folder.is_none() {
                        self.open_sequence += 1;
                        let id = FolderChoiceId(self.open_sequence);
                        self.pending_folder = Some((id, Some(action)));
                        host.apply(WindowCommand::ChooseFolder(id, initial));
                    }
                }
                PageEffect::Submit(change) if self.number_is_in_force(&change) => {
                    let effects = self.with_page(|page| page.change_answered(&change, &Ok(())));
                    self.run(effects, host);
                }
                PageEffect::Submit(change) => {
                    self.dispatch(WindowInput::Submit(change), host);
                }
                PageEffect::TakenBack(taken) => {
                    self.notices.borrow_mut().take_back(taken);
                    if !std::mem::replace(&mut rendered, true) {
                        host.apply(WindowCommand::Render);
                    }
                }
                PageEffect::Copy(request) => self.copy(request, host),
                PageEffect::Ask(request) => self.ask(request, self.focus.clone(), host),
            }
        }
    }

    pub(super) fn open_page_target(&mut self, target: OpenTarget, host: &mut dyn WindowHost) {
        self.open_sequence += 1;
        let id = PageOpenId(self.open_sequence);
        self.pending_open = Some(id);
        host.apply(WindowCommand::OpenPageTarget(id, target));
    }

    pub(super) fn folder_chosen(
        &mut self,
        id: FolderChoiceId,
        choice: FolderChoice,
        host: &mut dyn WindowHost,
    ) {
        let Some((_, Some(action))) = self.pending_folder.take_if(|(pending, _)| *pending == id)
        else {
            return;
        };
        if !self.folder_action_available(&action) {
            return;
        }
        self.focus = Some(action.clone());
        host.apply(WindowCommand::Focus(action));
        let error = match choice {
            FolderChoice::Cancelled => return,
            FolderChoice::Failed => tessera_i18n::ids::UI_FOLDER_CHOOSER_FAILED,
            FolderChoice::Selected(path) => match path.into_os_string().into_string() {
                Ok(path) => {
                    let effects = self.with_page(|page| page.folder_chosen(path));
                    self.run(effects, host);
                    return;
                }
                Err(_) => tessera_i18n::ids::ERROR_SYNC_FOLDER_INVALID,
            },
        };
        self.notices
            .borrow_mut()
            .say(Level::Failure, TextRef::new(error));
    }

    pub(super) fn folder_action_available(&self, action: &NodeId) -> bool {
        self.page()
            .and_then(|page| page.tree().get(action))
            .is_some_and(|node| node.enabled)
    }

    pub(super) fn about(&mut self, action: AboutAction, host: &mut dyn WindowHost) {
        match action {
            AboutAction::Refresh => {
                let effects = self.with_page(|page| page.session_changed());
                self.run(effects, host);
            }
            AboutAction::ResetLayouts => {
                self.ask(DialogRequest::ResetLayouts, self.focus.clone(), host);
            }
            AboutAction::Relaunch => {
                self.dispatch(WindowInput::Submit(PreferencesChange::Relaunch), host);
            }
            AboutAction::Quit => self.dispatch(WindowInput::Submit(PreferencesChange::Quit), host),
            AboutAction::ViewLicense => {
                self.open_page_target(OpenTarget::Url(super::super::LICENSE_URL.to_owned()), host);
            }
            AboutAction::ThirdPartyLicenses => {
                self.open_page_target(OpenTarget::ThirdPartyLicenses, host);
            }
            AboutAction::OpenLog
            | AboutAction::SaveNow
            | AboutAction::ViewFile
            | AboutAction::Arrange => {}
            AboutAction::OpenShortcuts => self.run(vec![PageEffect::ShowShortcutConflicts], host),
            AboutAction::CopyReport => {
                // The report is the platform's; its copy answers through `Copied` like ours.
                self.copying = Some(Copying::Platform);
                host.apply(WindowCommand::About(action));
            }
            AboutAction::Copy => host.apply(WindowCommand::About(action)),
            AboutAction::NewVersionNotes | AboutAction::Install | AboutAction::Remove => {}
        }
    }

    pub(super) fn settings(&mut self, request: SettingsRequest, host: &mut dyn WindowHost) {
        match request {
            SettingsRequest::Consent { action, status } => {
                self.ask(
                    DialogRequest::Consent { action, status },
                    self.focus.clone(),
                    host,
                );
            }
            SettingsRequest::OpenSection(section) => self.navigate(section, host),
            SettingsRequest::Copy(request) => self.copy(request, host),
            SettingsRequest::Notice(message) => {
                self.notices
                    .borrow_mut()
                    .say(Level::Info, TextRef::new(message));
            }
        }
    }
}
