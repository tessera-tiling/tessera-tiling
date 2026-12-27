// SPDX-License-Identifier: GPL-3.0-or-later
//! How the window drives the controller: applying its commands, running tasks, opening targets and About, the form, timers and the language.

use super::*;

impl App {
    /// Carries out one command of the controller with native views.
    pub(in crate::preferences::window) fn apply(&self, command: WindowCommand) {
        let after_toast = self.after_toast.replace(false);
        match command {
            WindowCommand::Present => self.present(),
            WindowCommand::Show(section) => self.show(Some(section)),
            WindowCommand::ShowPermissions => self.show(None),
            WindowCommand::AskPermission => self.ask_permission(),
            WindowCommand::Render => self.render(),
            WindowCommand::Refresh(node) => {
                self.with_prefs(|prefs| {
                    if let Some(mounted) = prefs.mounted.borrow_mut().as_mut() {
                        PageRenderer::refresh(&mut mounted.view, &node);
                    }
                });
            }
            WindowCommand::Form { narrow } => self.form(narrow),
            WindowCommand::ShowToast(toast) => {
                self.after_toast.set(true);
                self.with_prefs(|prefs| prefs.toast.show(Some(&toast)));
            }
            WindowCommand::HideToast => {
                let toast = self.ctx.toast();
                self.with_prefs(|prefs| prefs.toast.show(toast.as_ref()));
            }
            WindowCommand::ArmTimer(id, after) => {
                if after_toast {
                    self.toast_lifetime.set(Some(after));
                }
                self.arm(id, after);
            }
            WindowCommand::OpenQuestion(_) => self.open_question(),
            WindowCommand::CloseQuestion => self.close_question(),
            WindowCommand::Focus(node) => self.focus(&node),
            WindowCommand::Announce(text) => {
                // A live note of the page (a status line) that says it already speaks it; a toast the
                // page floats does not speak when it appears.
                let drawn = self.controller.borrow().page().is_some_and(|page| {
                    page.tree().nodes().any(|node| {
                        node.kind == tessera_ui::toolkit::component::NodeKind::Note
                            && node.live.is_some()
                            && node.text.as_ref() == Some(&text)
                    })
                });
                if drawn {
                    return;
                }
                self.ctx.announce(text);
                let toast = self.ctx.toast();
                self.with_prefs(|prefs| prefs.toast.show(toast.as_ref()));
            }
            WindowCommand::ClearSearch => self.clear_search(),
            WindowCommand::Retext => self.retext(),
            WindowCommand::SetScheme => self.render(),
            WindowCommand::Close => {
                self.with_prefs(|prefs| prefs.window.close());
            }
            WindowCommand::Submit(change) => {
                let me = self.me.clone();
                let sent = change.clone();
                self.host.submit(
                    change,
                    Box::new(move |outcome| {
                        if let Some(app) = me.upgrade() {
                            let saved = outcome.is_ok();
                            app.post(WindowInput::ChangeAnswered(sent, outcome));
                            // The session holds the new value: the page reads its model again.
                            if saved {
                                app.post(WindowInput::ModelChanged);
                            }
                        }
                    }),
                );
            }
            WindowCommand::Copy(text) => {
                let outcome = crate::clipboard::copy_text(&self.host.pasteboard, &text)
                    .map_err(|error| error.to_string());
                self.post(WindowInput::Copied(outcome));
            }
            WindowCommand::OpenUrl(url) => self.open_target(tessera_ui::OpenTarget::Url(url)),
            WindowCommand::OpenPageTarget(id, target) => {
                let outcome = self.host.opener.open(tessera_ui::OpenRequest { target });
                self.post(WindowInput::PageTargetOpened(id, outcome));
            }
            // A Mac offers no integration group: nothing to run.
            WindowCommand::RunIntegration(_) => {}
            WindowCommand::ChooseFolder(id, initial) => self.choose_folder(id, initial),
            WindowCommand::About(action) => self.about(action),
        }
    }

    pub(super) fn run_task(&self, task: Task) {
        self.queue.borrow_mut().push_back(task);
        if self.busy.replace(true) {
            return;
        }
        let mut after: Vec<NodeId> = Vec::new();
        loop {
            let Some(task) = self.queue.borrow_mut().pop_front() else {
                break;
            };
            let mut commands: Vec<WindowCommand> = Vec::new();
            // A box the reader flipped keeps what the tree says, whatever the page did
            // with the input (a refused edit changes nothing in the tree).
            if let Task::Input(input) = &task
                && let WindowInput::Edit(node, Edit::Press | Edit::Toggle(_)) = input.as_ref()
            {
                after.push(node.clone());
            }
            {
                let mut controller = self.controller.borrow_mut();
                match task {
                    Task::Input(input) => controller.handle(*input, &mut commands),
                    Task::Listed(listed) => controller.set_permission_listed(listed),
                }
            }
            for command in commands {
                self.apply(command);
            }
            // What the reader hears (a retry's answer) rides the toast layer.
            if self.ctx.voice().is_some() {
                self.with_prefs(|prefs| prefs.toast.refresh());
            }
            for node in after.drain(..) {
                self.apply(WindowCommand::Refresh(node));
            }
        }
        self.busy.set(false);
    }

    /// A failure to open is shown as an error toast, as on Windows.
    pub(super) fn open_target(&self, target: tessera_ui::OpenTarget) {
        if let Err(error) = self.host.opener.open(tessera_ui::OpenRequest { target }) {
            let error = crate::PrefsError::LicenseOpenFailed {
                reason: error.to_string(),
            };
            controls::say(&self.ctx, &error.text(&self.ctx.spoken()), true);
        }
    }

    pub(super) fn about(&self, action: tessera_ui::preferences::pages::about::Action) {
        use tessera_ui::preferences::pages::about::Action;
        let model = (self.host.snapshot)();
        match action {
            Action::CopyReport => {
                let text = DiagnosticsState::new(model, self.ctx.spoken()).report();
                self.apply(WindowCommand::Copy(text));
            }
            Action::ThirdPartyLicenses => {
                self.open_target(tessera_ui::OpenTarget::ThirdPartyLicenses);
            }
            // The core omits the integration group where the session offers none (macOS).
            _ => {}
        }
    }

    /// The window is laid out in its narrow or wide form: a window built in the other form
    /// is built again, on the page it shows.
    pub(super) fn form(&self, narrow: bool) {
        self.form.set(Some(narrow));
        let stale = self
            .with_prefs(|prefs| prefs.window.is_open() && prefs.compact != narrow)
            .unwrap_or(false);
        if stale {
            let shown = self.with_prefs(|prefs| prefs.shown.get());
            // The sheet of an open question belongs to the old window: the new one gets its own.
            let asked = self.question_open.get();
            if asked {
                self.close_question();
            }
            self.build_window(shown);
            self.with_prefs(|prefs| prefs.window.show());
            if let Some(shown) = shown {
                self.show(shown);
            }
            if asked {
                self.open_question();
            }
        }
    }

    /// The window closed: what it armed no longer matters.
    pub(super) fn cancel_timers(&self) {
        for armed in self.timers.borrow_mut().drain(..) {
            armed.pending.cancel();
        }
    }

    pub(super) fn arm(&self, id: TimerId, after: Duration) {
        let me = self.me.clone();
        let pending = crate::platform::runloop::once_after(
            after,
            Box::new(move || {
                if let Some(app) = me.upgrade() {
                    app.timers.borrow_mut().retain(|armed| armed.id != id);
                    app.post(WindowInput::Timer(id));
                }
            }),
        );
        self.timers.borrow_mut().push(Armed { id, pending });
    }

    /// The language of the snapshot is not the one the window speaks: the controller words
    /// the window again.
    pub(crate) fn follow_language(&self) {
        let locale = (self.host.snapshot)().locale;
        if self.ctx.spoken().locale() != locale {
            self.post(WindowInput::LanguageChanged(Rc::new(
                Localizer::with_locale(locale),
            )));
        }
    }
}
