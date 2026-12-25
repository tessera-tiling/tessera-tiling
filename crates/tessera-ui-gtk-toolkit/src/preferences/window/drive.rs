// SPDX-License-Identifier: GPL-3.0-or-later
//! How the window drives the controller: applying and submitting changes, integration jobs, announcements, timers and ticks, showing sections, and teardown.

use super::*;

impl App {
    /// Carries out one command of the controller with native widgets.
    pub(super) fn apply(&self, command: WindowCommand) {
        let after_toast = self.after_toast.replace(false);
        match command {
            WindowCommand::Present => {
                // The window is built when none is on screen, if the application has a look to
                // build it with; the launcher and the presentation functions build it first.
                if !self.ui().is_some_and(|ui| ui.visible())
                    && let Some(look) = self.look.borrow().clone()
                {
                    self.drop_ui();
                    self.build_window(&*look, None);
                }
                if let Some(window) = self.window() {
                    window.present();
                }
            }
            WindowCommand::Show(section) => self.show(section),
            // A Linux session has no permission to ask for.
            WindowCommand::ShowPermissions | WindowCommand::AskPermission => {}
            WindowCommand::Render | WindowCommand::SetScheme => self.render(),
            WindowCommand::Refresh(node) => {
                if let Some(view) = self.ui().and_then(|ui| ui.shown_view().cloned()) {
                    view.refresh_control(&node);
                }
            }
            WindowCommand::Form { narrow } => self.form(narrow),
            WindowCommand::ShowToast(toast) => {
                self.after_toast.set(true);
                if let Some(toasts) = self.ui().and_then(|ui| ui.toasts.clone()) {
                    toasts.show(Some(&toast));
                }
            }
            WindowCommand::HideToast => {
                let toast = self.controller.borrow().notices().toast();
                if let Some(toasts) = self.ui().and_then(|ui| ui.toasts.clone()) {
                    toasts.show(toast.as_ref());
                }
            }
            WindowCommand::ArmTimer(id, after) => {
                if after_toast {
                    self.toast_lifetime.set(Some(after));
                }
                self.arm(id, after);
            }
            WindowCommand::OpenQuestion(request) => {
                self.question_open.set(true);
                let Some(ui) = self.ui() else { return };
                let controller = self.controller.borrow();
                if let Some(tree) = controller.question() {
                    ui.question.show(
                        &request,
                        tree,
                        ui.window().as_ref().map(|window| window.upcast_ref()),
                    );
                }
            }
            WindowCommand::CloseQuestion => {
                self.question_open.set(false);
                if let Some(ui) = self.ui() {
                    ui.question.close();
                }
            }
            WindowCommand::Focus(node) => self.focus(&node),
            WindowCommand::Announce(text) => self.announce(&text),
            WindowCommand::ClearSearch => {
                if let Some(ui) = self.ui() {
                    ui.shell.search.set_text("");
                    ui.shell.set_query("");
                }
            }
            WindowCommand::Retext => self.retext(),
            WindowCommand::Close => {
                self.question_open.set(false);
                self.cancel_timers();
                if let Some(ui) = self.ui() {
                    ui.question.close();
                    if let Some(window) = ui.window() {
                        window.set_visible(false);
                    }
                }
            }
            WindowCommand::Submit(change) => self.submit(change),
            WindowCommand::Copy(text) => {
                let clipboard = self.ui().map_or_else(
                    || gtk4::gdk::Display::default().map(|display| display.clipboard()),
                    |ui| ui.window().map(|window| window.clipboard()),
                );
                let me = self.me.clone();
                crate::runtime::copy_text(clipboard, &text, move |kept| {
                    let Some(app) = me.upgrade() else { return };
                    let outcome =
                        kept.map_err(|failure| app.session.text(failure.message_id().as_str()));
                    app.post(WindowInput::Copied(outcome));
                });
            }
            WindowCommand::OpenUrl(url) => self.open_target(OpenTarget::Url(url)),
            WindowCommand::OpenPageTarget(id, target) => {
                let outcome = self.session.opener.open(OpenRequest { target });
                self.post(WindowInput::PageTargetOpened(id, outcome));
            }
            WindowCommand::ChooseFolder(id, initial) => self.choose_folder(id, initial),
            WindowCommand::RunIntegration(confirmed) => self.run_integration(confirmed),
            WindowCommand::About(action) => {
                use tessera_ui::preferences::pages::about::Action;
                // The report is the platform's: the page asked the window to copy it. Every
                // other action of the page is the controller's.
                if action == Action::CopyReport {
                    let model = (self.session.snapshot_provider)();
                    let text = AboutState::new(model, self.session.spoken()).report();
                    self.apply(WindowCommand::Copy(text));
                }
            }
        }
    }

    /// Sends `change` through the window's line to the session and reports the answer.
    pub(super) fn submit(&self, change: PreferencesChange) {
        let me = self.me.clone();
        let asked = change.clone();
        self.services.submit(
            change,
            Box::new(move |outcome| {
                let Some(app) = me.upgrade() else { return };
                let saved = outcome.is_ok();
                app.post(WindowInput::ChangeAnswered(asked, outcome));
                // The session holds the new value: the page reads its model again, in the
                // language the session now speaks.
                if saved {
                    app.post(WindowInput::ModelChanged);
                    app.follow_language();
                }
            }),
        );
    }

    /// Opens an owner-bound directory dialog. `select_folder` is one directory; a local
    /// `path()` is the native bytes, and dismiss is not a failure.
    pub(super) fn choose_folder(&self, id: FolderChoiceId, initial: Option<std::path::PathBuf>) {
        let Some(window) = self.window() else {
            self.post(WindowInput::FolderChosen(id, FolderChoice::Failed));
            return;
        };
        let dialog = gtk4::FileDialog::new();
        dialog.set_modal(true);
        dialog.set_title(&self.session.text("ui-folder-chooser-title"));
        if let Some(path) = initial.as_deref() {
            dialog.set_initial_folder(Some(&gtk4::gio::File::for_path(path)));
        }
        let me = self.me.clone();
        let kept = dialog.clone();
        dialog.select_folder(
            Some(&window),
            None::<&gtk4::gio::Cancellable>,
            move |result| {
                let _kept = kept;
                let Some(app) = me.upgrade() else { return };
                let choice = match result {
                    Ok(file) => file
                        .path()
                        .map(FolderChoice::Selected)
                        .unwrap_or(FolderChoice::Failed),
                    Err(error)
                        if error.matches(gtk4::DialogError::Dismissed)
                            || error.matches(gtk4::DialogError::Cancelled) =>
                    {
                        FolderChoice::Cancelled
                    }
                    Err(_) => FolderChoice::Failed,
                };
                app.post(WindowInput::FolderChosen(id, choice));
            },
        );
    }

    /// Opens `target` in the system default handler; a failure is shown as an error toast.
    pub(super) fn open_target(&self, target: OpenTarget) {
        if let Err(error) = self.session.opener.open(OpenRequest { target }) {
            let text = self.session.spoken().text_with_pairs(
                "error-ui-license-open-failed",
                &[("reason", error.to_string())],
            );
            self.session.say(Level::Failure, TextRef::verbatim(text));
            self.post(WindowInput::ModelChanged);
        }
    }

    /// Starts the integration change the reader consented to on a worker thread and reads it
    /// until it ends.
    pub(super) fn run_integration(&self, confirmed: Confirmed) {
        let Some(handle) = (self.session.snapshot_provider)().debug.integration else {
            return;
        };
        *self.job.borrow_mut() = Some(handle.spawn(confirmed));
        self.post(WindowInput::IntegrationStarted);
        let me = self.me.clone();
        glib::timeout_add_local(INTEGRATION_POLL_INTERVAL, move || {
            let Some(app) = me.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let result = app.job.borrow().as_ref().and_then(IntegrationJob::poll);
            let Some(result) = result else {
                return glib::ControlFlow::Continue;
            };
            app.job.take();
            app.post(WindowInput::IntegrationEnded(result));
            // The session holds what the change did: the page reads it again.
            app.post(WindowInput::ModelChanged);
            glib::ControlFlow::Break
        });
    }

    /// A new answer can have exactly the words of the previous answer.
    pub(super) fn hear(&self) {
        let voice = self.session.voice();
        let id = voice.as_ref().map(|node| node.id.clone());
        if *self.heard.borrow() == id {
            return;
        }
        self.heard.replace(id);
        if let Some(voice) = voice
            && let (Some(text), Some(live)) = (voice.accessible_name, voice.live)
            && let Some(toasts) = self.ui().and_then(|ui| ui.toasts.clone())
        {
            toasts.announce(&text.resolve(&self.session.spoken()), live);
        }
    }

    /// GTK does not announce an in-place update to a status label. Speak from the window,
    /// including when the same action reports the same text again.
    pub(super) fn announce(&self, text: &TextRef) {
        let spoken = text.resolve(&self.session.spoken());
        if let Some(window) = self.window() {
            crate::platform::announce(&window, &spoken);
        }
    }

    pub(super) fn arm(&self, id: TimerId, after: Duration) {
        let me = self.me.clone();
        let source = glib::timeout_add_local_once(after, move || {
            if let Some(app) = me.upgrade() {
                app.timers.borrow_mut().retain(|(armed, _)| *armed != id);
                app.post(WindowInput::Timer(id));
            }
        });
        self.timers.borrow_mut().push((id, source));
    }

    /// The window closed: what it armed no longer matters.
    pub(super) fn cancel_timers(&self) {
        for (_, source) in self.timers.borrow_mut().drain(..) {
            source.remove();
        }
    }

    /// Shows the page of `section` the controller holds: its view brings the peers to the tree,
    /// and the stack, the header and the navigation follow.
    pub(super) fn show(&self, section: SectionId) {
        let Some(ui) = self.ui() else { return };
        self.memory.remember(section);
        let before = ui.shown.replace(Some(section));
        if let Some(before) = before
            && before != section
            && let Some(view) = ui.view(before)
        {
            view.end_sheets();
        }
        if let Some(view) = ui.view(section) {
            if let Some(page) = self.controller.borrow().page() {
                let _ = view.render_page(
                    page,
                    self.controller
                        .borrow()
                        .finished_page()
                        .expect("the page is open"),
                );
            }
            view.set_compact(self.narrow.get());
        }
        ui.stack.set_visible_child_name(section.id());
        // The pages share one scroller: another section starts at its top.
        if before != Some(section)
            && let Some(scroller) = ui
                .stack
                .ancestor(gtk4::ScrolledWindow::static_type())
                .and_downcast::<gtk4::ScrolledWindow>()
        {
            let adjustment = scroller.vadjustment();
            adjustment.set_value(adjustment.lower());
        }
        ui.header.show(section);
        ui.shell.mark_active(section);
        if self.follows() == Follow::Listener {
            let general = (self.session.snapshot_provider)().general;
            self.listener.set((
                general.mcp_listener,
                general.mcp_switch_on(),
                general.mcp_mode,
                general.agent_revision,
            ));
        }
        self.follow_model(&ui);
    }

    /// What the open page reads again while it is on screen.
    fn follows(&self) -> Follow {
        self.controller
            .borrow()
            .page()
            .map_or(Follow::Nothing, |page| page.follows())
    }

    /// Reads the session again once a second while a page that follows it is on screen, and says
    /// what a listener that came or went means.
    pub(super) fn tick(&self) -> glib::ControlFlow {
        let Some(ui) = self.ui() else {
            return glib::ControlFlow::Break;
        };
        if !ui.visible() {
            return glib::ControlFlow::Continue;
        }
        match self.follows() {
            Follow::Nothing => {}
            Follow::Session => self.post(WindowInput::ModelChanged),
            Follow::Listener => {
                let general = (self.session.snapshot_provider)().general;
                let now = (
                    general.mcp_listener,
                    general.mcp_switch_on(),
                    general.mcp_mode,
                    general.agent_revision,
                );
                let previous = self.listener.replace(now);
                if previous != now
                    || self
                        .controller
                        .borrow()
                        .page()
                        .is_some_and(|p| p.follow_due())
                {
                    if previous.0 != now.0
                        && let Some(id) = now.0.status_message_id()
                        && let Some(window) = ui.window()
                    {
                        crate::platform::announce(&window, &id.text(&self.session.spoken()));
                    }
                    self.post(WindowInput::ModelChanged);
                }
            }
        }
        glib::ControlFlow::Continue
    }

    /// The window was destroyed: from outside when it is still the current one, which is the
    /// reader's close.
    pub(super) fn destroyed(&self, window: &gtk4::ApplicationWindow) {
        APPS.with_borrow_mut(|apps| {
            apps.retain(|(weak, _)| weak.upgrade().is_some_and(|other| &other != window));
        });
        // GLib clears the weak reference of the window before its `destroy` runs, so a `Ui`
        // whose window no longer upgrades is the one being destroyed.
        if self
            .ui()
            .is_some_and(|ui| ui.window().is_none_or(|current| &current == window))
        {
            self.ui.take();
            self.cancel_timers();
            self.post(WindowInput::Closed);
        }
    }
}
