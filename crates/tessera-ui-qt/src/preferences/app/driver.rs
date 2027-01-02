// SPDX-License-Identifier: GPL-3.0-or-later
//! How the window runs: posting input to the controller, drawing the page again, following the live session, integration jobs, the clipboard and the native commands.

use super::*;
use tessera_ui::preferences::pages::rows::stack_form_rows;

impl QtApp {
    /// Hands `input` to the controller: now, or after the one that runs when this comes from
    /// inside its own commands.
    pub fn post(&self, input: WindowInput) {
        if let WindowInput::LanguageChanged(localizer) = &input {
            *self.localizer.borrow_mut() = Rc::clone(localizer);
            self.renderer
                .borrow_mut()
                .set_localizer(Rc::clone(localizer));
            self.dialog.borrow_mut().set_localizer(Rc::clone(localizer));
            self.question
                .borrow_mut()
                .set_localizer(Rc::clone(localizer));
        }
        self.queue.borrow_mut().push_back(input);
        if self.busy.replace(true) {
            return;
        }
        {
            let mut heard = self.heard.borrow_mut();
            heard.text.clear();
            heard.focus.clear();
        }
        loop {
            let Some(input) = self.queue.borrow_mut().pop_front() else {
                break;
            };
            let mut commands: Vec<WindowCommand> = Vec::new();
            let previous = self.controller.borrow().notices().voice();
            self.controller.borrow_mut().handle(input, &mut commands);
            // A repeated failure has no new toast to carry its announcement.
            if let Some(voice) = self.controller.borrow().notices().voice()
                && voice.live == Some(tessera_ui::toolkit::component::Live::Assertive)
                && previous.is_none_or(|old| old.id != voice.id)
                && let Some(words) = voice.accessible_name
            {
                bridge::announce(Announcement::Alert(
                    words.resolve(&self.localizer()).replace('\n', " "),
                ));
            }
            for command in commands {
                self.host.borrow_mut().apply(command);
            }
        }
        self.busy.set(false);
    }

    /// The page of the controller is drawn again, and the panels read it.
    pub(super) fn render_page(&self) {
        {
            let controller = self.controller.borrow();
            if let (Some(page), Some(tree)) = (controller.page(), controller.finished_page()) {
                let tree = stack_form_rows(tree, &self.drawn());
                let rendered = self.renderer.borrow_mut().render(&tree);
                debug_assert!(rendered.is_ok(), "the page realizes in containers");
                match page.dialog() {
                    Some(sheet) => {
                        let _ = self.dialog.borrow_mut().render(sheet);
                    }
                    None => self.dialog.borrow_mut().reset(),
                }
            }
        }
        bridge::announce(Announcement::Rendered);
    }

    /// While the page of `section` follows the session (the listener, the windows), the page
    /// reads the session again once a second, until another page or a closed window.
    pub(super) fn follow(&self, section: SectionId) {
        let generation = self.follow.get() + 1;
        self.follow.set(generation);
        if self
            .controller()
            .page()
            .is_some_and(|page| page.follows() != Follow::Nothing)
        {
            self.follow_tick(generation, section);
        }
    }

    pub(super) fn follow_tick(&self, generation: u64, section: SectionId) {
        let me = self.me.clone();
        (self.platform.after)(
            tessera_ui::application::FOLLOW_REFRESH,
            Box::new(move || {
                let Some(app) = me.upgrade() else {
                    return;
                };
                let shown = {
                    let controller = app.controller.borrow();
                    controller.is_open() && controller.shown() == section
                };
                if app.follow.get() == generation && shown {
                    if app
                        .controller
                        .borrow()
                        .page()
                        .is_none_or(|page| page.follow_due())
                    {
                        app.post(WindowInput::ModelChanged);
                    }
                    app.follow_tick(generation, section);
                }
            }),
        );
    }

    /// Runs the integration change the reader confirmed in the question, on a worker thread,
    /// and tells the controller when it started and when it ended.
    pub(super) fn run_integration(&self, confirmed: Confirmed) {
        let Some(handle) = (self.snapshot)().debug.integration else {
            return;
        };
        *self.job.borrow_mut() = Some(handle.spawn(confirmed));
        self.post(WindowInput::IntegrationStarted);
        self.poll_job();
    }

    pub(super) fn poll_job(&self) {
        let me = self.me.clone();
        (self.platform.after)(
            INTEGRATION_POLL_INTERVAL,
            Box::new(move || {
                let Some(app) = me.upgrade() else {
                    return;
                };
                let result = app.job.borrow().as_ref().and_then(IntegrationJob::poll);
                let Some(result) = result else {
                    app.poll_job();
                    return;
                };
                *app.job.borrow_mut() = None;
                app.post(WindowInput::IntegrationEnded(result));
            }),
        );
    }

    /// Puts `text` on the clipboard and tells the controller whether it was kept.
    pub(super) fn copy(&self, text: &str) {
        let me = self.me.clone();
        (self.platform.copy)(
            text,
            Box::new(move |kept| {
                if let Some(app) = me.upgrade() {
                    let outcome = if kept {
                        Ok(())
                    } else {
                        Err(app
                            .localizer
                            .borrow()
                            .text(tessera_ui::ClipboardFailure::NotKept.message_id()))
                    };
                    app.post(WindowInput::Copied(outcome));
                }
            }),
        );
    }

    /// Carries out `command` with Qt; the host already took note of it.
    /// Moves the keyboard focus to the sidebar row realizing `node`, if one does. A sidebar row
    /// is the window's own: the panels focus only their nodes.
    pub fn focus_sidebar_row(&self, node: &NodeId) {
        if let Some(at) = self.sidebar_position(node) {
            bridge::announce(Announcement::FocusSection(at));
        }
    }

    /// The place in the sidebar of the row realizing `node`, if one does.
    pub fn sidebar_position(&self, node: &NodeId) -> Option<i32> {
        let at = self
            .sections()
            .iter()
            .position(|section| nav_item_id(*section) == *node)?;
        i32::try_from(at).ok()
    }

    /// Opens the native directory dialog owned by the preferences window.
    pub(super) fn choose_folder(&self, id: FolderChoiceId, initial: Option<&std::path::Path>) {
        let title = self.localizer.borrow().text("ui-folder-chooser-title");
        let me = self.me.clone();
        let started = crate::platform::shim::choose_folder(
            &title,
            initial,
            Box::new(move |code, path| {
                if let Some(app) = me.upgrade() {
                    app.post(WindowInput::FolderChosen(id, folder_choice(code, path)));
                }
            }),
        );
        if !started {
            self.post(WindowInput::FolderChosen(id, FolderChoice::Failed));
        }
    }

    pub(super) fn native(&self, command: WindowCommand) {
        if let WindowCommand::RunIntegration(confirmed) = command {
            self.run_integration(confirmed);
            return;
        }
        match &command {
            WindowCommand::Present => bridge::announce(Announcement::Present),
            WindowCommand::Show(section) => {
                self.render_page();
                if let Some(at) = self.sections().iter().position(|shown| shown == section) {
                    bridge::announce(Announcement::OpenSection(i32::try_from(at).unwrap_or(0)));
                }
                self.follow(*section);
            }
            WindowCommand::ShowToast(toast) => {
                let message = toast
                    .text
                    .as_ref()
                    .map_or_else(String::new, |text| text.resolve(&self.localizer.borrow()));
                bridge::announce(Announcement::Toast {
                    message,
                    error: toast.level == Level::Failure,
                });
            }
            WindowCommand::Render | WindowCommand::Retext => self.render_page(),
            WindowCommand::HideToast => bridge::announce(Announcement::ToastHidden),
            WindowCommand::Announce(text) => {
                let mut heard = self.heard.borrow_mut();
                heard.text = text.resolve(&self.localizer.borrow());
                heard.seq += 1;
            }
            WindowCommand::Focus(node) => {
                {
                    let mut heard = self.heard.borrow_mut();
                    heard.focus = node.to_string();
                    heard.seq += 1;
                }
                self.focus_sidebar_row(node);
            }
            WindowCommand::OpenQuestion(_) => {
                if let Some(tree) = self.controller.borrow().question() {
                    let _ = self.question.borrow_mut().render(tree);
                }
                bridge::announce(Announcement::Rendered);
            }
            WindowCommand::CloseQuestion => bridge::announce(Announcement::Rendered),
            WindowCommand::Close => bridge::announce(Announcement::Close),
            WindowCommand::ClearSearch => bridge::announce(Announcement::ClearSearch),
            WindowCommand::Refresh(node) => self.renderer.borrow_mut().refresh(node),
            WindowCommand::ArmTimer(id, after) => {
                let me = self.me.clone();
                let id = *id;
                (self.platform.after)(
                    *after,
                    Box::new(move || {
                        if let Some(app) = me.upgrade() {
                            app.post(WindowInput::Timer(id));
                        }
                    }),
                );
            }
            WindowCommand::Submit(change) => {
                let me = self.me.clone();
                let sent = change.clone();
                self.port.submit(
                    change.clone(),
                    Box::new(move |outcome| {
                        if let Some(app) = me.upgrade() {
                            app.post(WindowInput::ChangeAnswered(sent, outcome));
                        }
                    }),
                );
            }
            WindowCommand::Copy(text) => self.copy(text),
            // The diagnostic report is the one About action the platform carries out.
            WindowCommand::About(AboutAction::CopyReport) => {
                let report =
                    AboutState::new((self.snapshot)(), Rc::clone(&self.localizer.borrow()))
                        .report();
                self.copy(&report);
            }
            WindowCommand::OpenUrl(url) => {
                let _ = self.platform.opener.open(OpenRequest {
                    target: OpenTarget::Url(url.clone()),
                });
            }
            WindowCommand::OpenPageTarget(id, target) => {
                let result = self.platform.opener.open(OpenRequest {
                    target: target.clone(),
                });
                self.post(WindowInput::PageTargetOpened(*id, result));
            }
            WindowCommand::ChooseFolder(id, initial) => self.choose_folder(*id, initial.as_deref()),
            // The commands of the pages and the chrome that QML still holds are carried out
            // by their panels until each is cut over.
            _ => {}
        }
    }
}

/// Converts the native reply, keeping non-UTF-8 path bytes intact.
fn folder_choice(code: i32, path: Vec<u8>) -> FolderChoice {
    use std::os::unix::ffi::OsStringExt;
    match code {
        0 => FolderChoice::Cancelled,
        1 => FolderChoice::from_local_selection(
            true,
            Some(std::ffi::OsString::from_vec(path).into()),
        ),
        _ => FolderChoice::Failed,
    }
}
