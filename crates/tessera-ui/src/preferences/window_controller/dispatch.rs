// SPDX-License-Identifier: GPL-3.0-or-later
//! How the controller routes one WindowInput to the page, the dialogs and the window.

use super::*;

impl WindowController {
    /// Runs `input` and sends what follows to `host`.
    pub fn handle(&mut self, input: WindowInput, host: &mut dyn WindowHost) {
        let before = self.notices.borrow().toast();
        self.dispatch(input, host);
        self.float_new_toast(before, host);
        self.arm_page_toast(host);
        self.follow_page_sheet(host);
    }

    /// The page's sheet opened or closed: a rebuild waits for it like for a question.
    pub(super) fn follow_page_sheet(&mut self, host: &mut dyn WindowHost) {
        let open = self
            .page
            .as_ref()
            .is_some_and(|page| page.dialog().is_some());
        if open == std::mem::replace(&mut self.page_sheet, open) {
            return;
        }
        if open {
            self.phase.sheet_opened();
        } else {
            self.phase.sheet_closed();
            if !self.phase.sheet_open() && std::mem::take(&mut self.retext_pending) {
                self.retext(host);
            }
        }
    }

    pub(super) fn dispatch(&mut self, input: WindowInput, host: &mut dyn WindowHost) {
        match input {
            WindowInput::Undo => self.undo(!self.undo_button_focused(), host),
            WindowInput::UndoKey { button_focused } => self.undo(!button_focused, host),
            WindowInput::ToastHeld { toast, held } => self.hold_window_toast(&toast, held, host),
            WindowInput::Open { page } => self.open(page.as_deref(), host),
            WindowInput::Closed => {
                self.closed();
                if std::mem::take(&mut self.license_asked) {
                    // Nobody is there to hear the answer.
                    self.expired.push(PreferencesChange::StopLicenseWait);
                    host.apply(WindowCommand::Submit(PreferencesChange::StopLicenseWait));
                }
            }
            WindowInput::Edit(node, edit) => self.edit(&node, edit, host),
            WindowInput::Focused(node) => {
                if let Some(page) = self.page.as_deref_mut() {
                    page.focused(&node);
                }
                self.focus = Some(node);
            }
            WindowInput::Escape => self.escape(host),
            WindowInput::Width(width) => {
                self.shell.set_width(width);
                let narrow = self.shell.narrow();
                if self.narrow.replace(narrow) != Some(narrow) {
                    host.apply(WindowCommand::Form { narrow });
                }
            }
            WindowInput::SectionPicked(section) => self.navigate(section, host),
            WindowInput::Search(text) => {
                if text != self.search {
                    self.search = text;
                    host.apply(WindowCommand::Render);
                }
            }
            WindowInput::Ask {
                request,
                focus_return,
            } => self.ask(request, focus_return, host),
            WindowInput::AskIntegrationInstall => {
                if let Some(model) = self.snapshot()
                    && model.welcome.is_none()
                    && let Some(handle) = model.debug.integration
                {
                    self.open(Some(SectionId::Session.id()), host);
                    match handle.fresh_status() {
                        Some(status) if status.state == crate::IntegrationState::Absent => {
                            self.ask(
                                DialogRequest::Consent {
                                    action: crate::IntegrationAction::Install,
                                    status,
                                },
                                None,
                                host,
                            );
                        }
                        Some(_) => {}
                        // A state that could not be read now may name an install that is done:
                        // the page that offers the change shows its own failure.
                        None => {
                            self.pending_integration = Some(crate::IntegrationAction::Install);
                            self.dispatch(
                                WindowInput::IntegrationEnded(Err(crate::IntegrationError {
                                    fault: crate::IntegrationFault::Interrupted,
                                    detail: String::new(),
                                })),
                                host,
                            );
                        }
                    }
                }
            }
            WindowInput::QuestionClosed => {
                self.dismiss_dialog();
                self.answered(DialogResult::Closed, false, host);
            }
            WindowInput::Timer(id) => self.timer(id, host),
            WindowInput::PageToastHeld { toast, held } => self.hold_page_toast(toast, held, host),
            WindowInput::Reorder { node, arrow } => {
                if let Some((from, to)) = self.page().and_then(|page| page.reorder(&node, arrow)) {
                    self.move_item(from, to, true, host);
                }
            }
            WindowInput::Drop { node, onto } => {
                if let Some((from, to)) = self.page().and_then(|page| page.drop_onto(&node, &onto))
                {
                    self.move_item(from, to, false, host);
                }
            }
            WindowInput::Submit(change) => {
                let id = self.next_timer();
                self.capture(id, &change);
                self.waiting.push((id, change.clone()));
                self.license_asked |= matches!(
                    change,
                    PreferencesChange::ActivateLicense(_)
                        | PreferencesChange::ConfirmInstallation(_)
                        | PreferencesChange::DeactivateSeat
                );
                if let Some(node) = &self.editing {
                    self.edited.push((change.clone(), node.clone()));
                }
                host.apply(WindowCommand::Submit(change));
                host.apply(WindowCommand::ArmTimer(id, ANSWER_TIMEOUT));
            }
            WindowInput::ChangeAnswered(change, outcome) => {
                if let Some(at) = self.expired.iter().position(|late| *late == change) {
                    self.expired.remove(at);
                    return;
                }
                let answered = self
                    .waiting
                    .iter()
                    .position(|(_, sent)| *sent == change)
                    .map(|at| self.waiting.remove(at).0);
                self.notices
                    .borrow_mut()
                    .record(&change, &outcome, self.terms);
                if self.restoring.as_ref() == Some(&change) {
                    self.restoring = None;
                    if outcome.is_ok() {
                        self.notices.borrow_mut().say(
                            Level::Info,
                            TextRef::new(super::super::RESET_LAYOUTS_DONE_ID),
                        );
                    }
                }
                let edited = self
                    .edited
                    .iter()
                    .position(|(sent, _)| *sent == change)
                    .map(|at| self.edited.remove(at).1);
                self.follow_session();
                let mut effects: Vec<_> = self
                    .left
                    .iter_mut()
                    .flat_map(|page| page.change_answered(&change, &outcome))
                    .filter(|effect| matches!(effect, PageEffect::Submit(_)))
                    .collect();
                effects.extend(self.with_page(|page| page.change_answered(&change, &outcome)));
                self.run(effects, host);
                if let Some(id) = answered {
                    self.accept(id, &change, outcome.is_ok(), host);
                }
                host.apply(WindowCommand::Render);
                // The tree holds the confirmed value already, so drawing it changes nothing on
                // the control the reader moved: the control shows that value again.
                if let (Some(node), Err(_)) = (edited, &outcome) {
                    host.apply(WindowCommand::Refresh(node));
                }
                self.page_feedback(host);
                self.resend_next(host);
            }
            WindowInput::Copied(outcome) => {
                let Some(copying) = self.copying.take() else {
                    return;
                };
                let effects = self.with_page(|page| page.copied(outcome.clone()));
                if let Copying::Text(request) = copying
                    && effects.is_empty()
                    && outcome.is_ok()
                {
                    self.notices
                        .borrow_mut()
                        .say(Level::Info, TextRef::new(request.confirmation));
                }
                self.run(effects, host);
                self.page_feedback(host);
            }
            WindowInput::PageTargetOpened(id, outcome) => {
                if self.pending_open == Some(id) {
                    self.pending_open = None;
                    let effects = self.with_page(|page| page.target_opened(outcome));
                    self.run(effects, host);
                }
            }
            WindowInput::FolderChosen(id, choice) => self.folder_chosen(id, choice, host),
            WindowInput::PickEnded(outcome) => {
                let effects = self.with_page(|page| page.pick_ended(outcome));
                self.run(effects, host);
                self.page_feedback(host);
            }
            WindowInput::SearchHit { section, anchor } => {
                // An opened result empties the query: the next search is not typed after the old one.
                self.search.clear();
                host.apply(WindowCommand::ClearSearch);
                self.navigate(section, host);
                let effects = self.with_page(|page| page.reveal(&anchor));
                self.run(effects, host);
                let node = self.page.as_ref().and_then(|page| {
                    page.tree()
                        .nodes()
                        .find(|node| node.anchor.as_deref() == Some(anchor.as_str()))
                        .map(|node| node.id.clone())
                });
                if let Some(node) = node {
                    self.focus = Some(node.clone());
                    host.apply(WindowCommand::Focus(node));
                }
            }
            WindowInput::IntegrationStarted => {
                let effects = self.with_page(|page| page.integration_started());
                self.run(effects, host);
            }
            WindowInput::IntegrationEnded(result) => {
                if let Some(action) = self.pending_integration.take() {
                    let effects = self.with_page(|page| page.integration_finished(action, &result));
                    self.run(effects, host);
                }
            }
            WindowInput::ModelChanged => {
                self.follow_session();
                let required = self.shell.shown().descriptor().requires;
                if self.open && self.resolve_current() {
                    if !self.questions.is_empty() {
                        self.questions.clear();
                        self.phase.sheet_closed();
                        host.apply(WindowCommand::CloseQuestion);
                    }
                    self.dismiss_dialog();
                    self.show_resolved(host);
                    if self
                        .seen
                        .as_ref()
                        .is_some_and(|model| !model.features.shows(required))
                    {
                        host.apply(WindowCommand::Announce(TextRef::new(
                            tessera_i18n::ids::UI_PRO_ENDED,
                        )));
                    }
                    host.apply(WindowCommand::Render);
                } else if self.open {
                    for page in &mut self.left {
                        page.session_changed();
                    }
                    let effects = self.with_page(|page| page.session_changed());
                    if let Some((_, Some(action))) = &self.pending_folder
                        && !self.folder_action_available(action)
                    {
                        self.invalidate_folder_choice();
                    }
                    self.run(effects, host);
                    host.apply(WindowCommand::Render);
                    if let Some(node) = self.page.as_mut().and_then(|p| p.session_focus()) {
                        self.focus = Some(node.clone());
                        host.apply(WindowCommand::Focus(node));
                    }
                }
            }
            WindowInput::LanguageChanged(localizer) => {
                if let Some(pages) = &self.pages {
                    pages.set_localizer(Rc::clone(&localizer));
                }
                self.localizer = localizer;
                if !self.open {
                    self.phase.mark_stale(());
                } else if self.phase.sheet_open() {
                    self.retext_pending = true;
                } else {
                    self.retext(host);
                }
            }
            WindowInput::SchemeChanged => {
                if self.open {
                    host.apply(WindowCommand::SetScheme);
                }
            }
        }
    }
}
