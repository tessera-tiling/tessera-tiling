// SPDX-License-Identifier: GPL-3.0-or-later
//! NativeWindow: the window as the core's controller reads it back (visible section, toast, question, focus, timers, width and sidebar order).

use super::*;

/// The native window as the window contract of the kit reads it back from its widgets: it obeys
/// the commands of a controller the test drives and answers what the widgets show (the section on
/// screen, the toast, the question, the timers armed). It exists for that test; no provider code
/// uses it.
#[doc(hidden)]
pub struct NativeWindow {
    pub(super) app: Rc<App>,
}

impl NativeWindow {
    /// A window of `app`, drawn with `look`, that shows what `services` read and sends its
    /// changes there. Nothing is on screen until a controller sends [`WindowCommand::Present`].
    #[must_use]
    pub fn new(
        app: &gtk4::Application,
        look: Rc<dyn GtkLook>,
        services: &PreferencesServices,
    ) -> Self {
        let window = App::new(app, services);
        window.keep_look(look);
        Self { app: window }
    }

    /// A closed controller over the notices of this window, with no pages: the kit scripts its
    /// inputs and this window carries out the commands.
    #[must_use]
    pub fn controller(&self) -> WindowController {
        let session = &self.app.session;
        WindowController::sharing(
            session.shared_notices(),
            (session.snapshot_provider)().general.terms,
            session.spoken(),
        )
    }

    /// Opens the window as the reader asks for it, through the window's own controller: built
    /// with its look when none is on screen, on `page` or the page of the snapshot.
    pub fn open(&self, page: Option<&str>) {
        let Some(look) = self.app.look.borrow().clone() else {
            return;
        };
        self.app.open(&*look, page);
    }

    /// Hands `input` to the window's own controller, as a control of the window does.
    pub fn post(&self, input: WindowInput) {
        self.app.post(input);
    }

    /// The native window, while there is one.
    #[must_use]
    pub fn window(&self) -> Option<gtk4::ApplicationWindow> {
        self.app.window()
    }

    /// The row of the sidebar that realizes the section `section`.
    #[must_use]
    pub fn sidebar_row(&self, section: SectionId) -> Option<gtk4::Widget> {
        let ui = self.app.ui()?;
        let mut row = ui.shell.list.first_child();
        while let Some(widget) = row {
            if SectionId::from_id(&widget.widget_name()) == Some(section) {
                return Some(widget);
            }
            row = widget.next_sibling();
        }
        None
    }

    /// Whether the window is on screen.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.app.ui().is_some_and(|ui| ui.visible())
    }

    /// The section whose page the stack shows.
    #[must_use]
    pub fn section(&self) -> Option<SectionId> {
        let ui = self.app.ui()?;
        SectionId::from_id(&ui.stack.visible_child_name()?)
    }

    /// Whether a toast is floating over the window.
    #[must_use]
    pub fn toast_shown(&self) -> bool {
        self.app
            .ui()
            .and_then(|ui| ui.toasts.clone())
            .is_some_and(|toasts| toasts.is_shown())
    }

    /// Whether a question is open.
    #[must_use]
    pub fn question_open(&self) -> bool {
        self.app.question_open.get()
    }

    /// The row of the sidebar that holds the keyboard focus, as the node the core names it by.
    #[must_use]
    pub fn focused(&self) -> Option<NodeId> {
        let ui = self.app.ui()?;
        let focus = gtk4::prelude::RootExt::focus(&ui.window()?)?;
        let mut row = Some(focus);
        while let Some(widget) = row {
            if let Some(section) = SectionId::from_id(&widget.widget_name())
                && widget.is::<gtk4::ListBoxRow>()
            {
                return Some(nav_item_id(section));
            }
            row = widget.parent();
        }
        None
    }

    /// The tree the window shows: its open question or sheet, else its page.
    #[must_use]
    pub fn tree(&self) -> Option<tessera_ui::toolkit::component::Tree> {
        let controller = self.app.controller.borrow();
        let sheet = tessera_ui::preferences::pages::driver::active_sheet(
            controller.question(),
            controller.page(),
        );
        sheet.cloned().or_else(|| controller.finished_page())
    }

    /// The control that realizes the node `id` of the page on screen or of its editor; the whole
    /// widget of a node that has no control.
    #[must_use]
    pub fn control(&self, id: &NodeId) -> Option<gtk4::Widget> {
        let ui = self.app.ui()?;
        let view = ui.shown_view()?;
        view.control(id).or_else(|| view.native(id))
    }

    /// The timers armed and not yet fired, oldest first.
    #[must_use]
    pub fn armed(&self) -> Vec<TimerId> {
        self.app.timers.borrow().iter().map(|(id, _)| *id).collect()
    }

    /// Whether the window is in its narrow form.
    #[must_use]
    pub fn narrow(&self) -> bool {
        self.app.narrow.get()
    }

    /// How long the window keeps the last toast it floated.
    #[must_use]
    pub fn toast_lifetime(&self) -> Option<Duration> {
        self.app.toast_lifetime.get()
    }

    /// The sections of the sidebar, top to bottom.
    #[must_use]
    pub fn sidebar_order(&self) -> Vec<SectionId> {
        let Some(ui) = self.app.ui() else {
            return Vec::new();
        };
        let mut order = Vec::new();
        let mut row = ui.shell.list.first_child();
        while let Some(widget) = row {
            order.extend(SectionId::from_id(&widget.widget_name()));
            row = widget.next_sibling();
        }
        order
    }
}

impl tessera_ui::preferences::window_controller::WindowHost for NativeWindow {
    fn apply(&mut self, command: WindowCommand) {
        self.app.apply(command);
    }
}
