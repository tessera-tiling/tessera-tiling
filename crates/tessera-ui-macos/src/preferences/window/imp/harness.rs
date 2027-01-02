// SPDX-License-Identifier: GPL-3.0-or-later
//! The window contract of the AppKit window, read back from its native views.
//!
//! [`MacHarness`] is the native window as the kit sees it: it obeys the commands of a
//! controller the test drives and answers what the views show (the section selected in the
//! sidebar, the sheet, the toast, the timers armed). `assert_window_conforms` compares each
//! answer with the headless reference.

use std::rc::Rc;

use tessera_ui::SectionId;
use tessera_ui::preferences::pages::nav;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowHost, WindowInput,
};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::id::NodeId;

use super::{App, PREFS};
use crate::PasteboardTarget;
use crate::preferences::widgets::holds_focus;
use crate::preferences::window::PrefsHost;

/// The native window of one test, and the controller it obeys.
pub struct MacHarness {
    app: Rc<App>,
}

impl MacHarness {
    /// A window that shows what `snapshot` reads and sends its changes to `on_change`.
    pub fn new(
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    ) -> Self {
        Self::with_sections(snapshot, on_change, Vec::new())
    }

    /// A native window with the session's contributed pages.
    pub fn with_sections(
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) -> Self {
        Self::with_permission(
            snapshot,
            on_change,
            sections,
            crate::preferences::permission::system_permission(),
        )
    }

    fn with_permission(
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
        permission: crate::preferences::permission::SystemPermission,
    ) -> Self {
        let localizer = tessera_i18n::Localizer::with_locale((snapshot)().locale);
        let host = PrefsHost {
            snapshot,
            on_change,
            open_windows: Rc::new(|| tessera_ui::preferences::OpenWindows::Unsupported),
            click_picker: None,
            work_area_width: Rc::default(),
            pasteboard: PasteboardTarget::Named("tessera-window-contract".to_owned()),
            opener: Rc::new(tessera_ui::UnsupportedOpener),
            sections,
            permission,
        };
        Self {
            app: App::new(host, &localizer),
        }
    }

    /// The window is transparent and click-through when it shows, as the native runner has it.
    #[must_use]
    pub fn invisible(self) -> Self {
        self.app.invisible.set(true);
        self
    }

    /// Builds the native Preferences window for inspection without ordering or activating it.
    pub fn build_offscreen(
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        width: u32,
        section: SectionId,
    ) -> Self {
        Self::build_offscreen_with(snapshot, Vec::new(), width, section)
    }

    /// [`build_offscreen`](Self::build_offscreen) with the session's contributed pages.
    pub fn build_offscreen_with(
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
        width: u32,
        section: SectionId,
    ) -> Self {
        use tessera_ui::preferences::pages::permission::UnsupportedProbe;
        let permission = crate::preferences::permission::permission_with(Rc::new(UnsupportedProbe));
        let harness = Self::with_permission(snapshot, Rc::new(|_| Ok(())), sections, permission);
        harness.app.host.work_area_width.set(Some(width));
        harness.post(WindowInput::Width(width));
        harness.app.build_window(Some(Some(section)));
        harness
    }
    /// A closed controller over the notices of this window, with no pages: the kit scripts its
    /// inputs and this window carries out the commands.
    #[must_use]
    pub fn controller(&self) -> WindowController {
        WindowController::sharing(
            self.app.ctx.shared_notices(),
            (self.app.host.snapshot)().general.terms,
            self.app.ctx.spoken(),
        )
    }
}

/// Native input into the window the production controller drives, for the shared keyboard
/// suite: the window, the sidebar table and the question sheet as live AppKit objects.
impl MacHarness {
    /// Hands `input` to the window's own controller, as a control of the window does.
    pub fn post(&self, input: WindowInput) {
        self.app.post(input);
    }

    /// The live Preferences window, when one is built.
    pub fn window(&self) -> Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> {
        PREFS.with_borrow(|prefs| {
            prefs
                .as_ref()
                .map(|prefs| objc2::Message::retain(prefs.window.native()))
        })
    }

    /// The entries of the native compact pop-up.
    pub fn picker_items(&self) -> Vec<String> {
        self.app
            .with_prefs(|prefs| {
                prefs
                    .section_picker
                    .as_ref()
                    .expect("compact window")
                    .view()
                    .itemTitles()
                    .iter()
                    .map(|item| item.to_string())
                    .collect()
            })
            .expect("open window")
    }

    /// Leave a query in the open results panel across the next model change.
    pub fn search_for(&self, query: &str) {
        self.app.with_prefs(|prefs| {
            prefs.search_state.borrow_mut().set_query(query);
            super::search::refresh_results(prefs, self.app.mtm(), &self.app.ctx);
        });
    }

    pub fn has_search_hit(&self) -> bool {
        self.app
            .with_prefs(|prefs| prefs.results.first_run().is_some())
            .unwrap_or(false)
    }

    /// The live sidebar list of pages.
    pub fn sidebar_table(&self) -> Option<objc2::rc::Retained<objc2_app_kit::NSView>> {
        PREFS.with_borrow(|prefs| {
            prefs
                .as_ref()
                .map(|prefs| objc2::Message::retain(prefs.sidebar.table()))
        })
    }

    /// The row of the sidebar list that shows `section`.
    pub fn sidebar_row(&self, section: SectionId) -> Option<usize> {
        let page = PREFS.with_borrow(|prefs| {
            prefs.as_ref().and_then(|prefs| {
                prefs
                    .sections
                    .borrow()
                    .iter()
                    .find(|&&(shown, _)| shown == section)
                    .map(|&(_, page)| page)
            })
        })?;
        PREFS.with_borrow(|prefs| prefs.as_ref()?.sidebar.row_of(page))
    }
}

impl WindowHost for MacHarness {
    fn apply(&mut self, command: WindowCommand) {
        match command {
            // The controller of the kit has no pages, so it holds no tree to draw: the window asks
            // and ends the question through its own controller.
            WindowCommand::OpenQuestion(request) => self.app.post(WindowInput::Ask {
                request,
                focus_return: None,
            }),
            WindowCommand::CloseQuestion => self.app.post(WindowInput::Escape),
            command => self.app.apply(command),
        }
    }
}

/// What the views show, as the window contract of the kit asks it (`tessera_ui_test_support::conformance::WindowHarness`).
impl MacHarness {
    pub fn visible(&self) -> bool {
        PREFS.with_borrow(|prefs| {
            prefs
                .as_ref()
                .is_some_and(|prefs| prefs.window.is_visible())
        })
    }

    pub fn section(&self) -> Option<SectionId> {
        PREFS.with_borrow(|prefs| prefs.as_ref().and_then(|prefs| prefs.shown.get()))
    }

    pub fn toast_shown(&self) -> bool {
        PREFS.with_borrow(|prefs| prefs.as_ref().is_some_and(|prefs| prefs.toast.shown()))
    }

    pub fn question_open(&self) -> bool {
        self.app.question_open.get()
    }

    pub fn focused(&self) -> Option<NodeId> {
        PREFS.with_borrow(|prefs| {
            let prefs = prefs.as_ref()?;
            holds_focus(prefs.sidebar.table())
                .then(|| prefs.shown.get())
                .flatten()
                .map(nav::item_id)
        })
    }

    pub fn armed(&self) -> Vec<TimerId> {
        self.app
            .timers
            .borrow()
            .iter()
            .map(|armed| armed.id)
            .collect()
    }

    pub fn narrow(&self) -> bool {
        self.app.form.get().unwrap_or(false)
    }

    pub fn toast_lifetime(&self) -> Option<std::time::Duration> {
        self.app.toast_lifetime.get()
    }

    pub fn sidebar_order(&self) -> Vec<SectionId> {
        PREFS.with_borrow(|prefs| {
            let Some(prefs) = prefs.as_ref() else {
                return Vec::new();
            };
            prefs
                .sidebar
                .pages()
                .into_iter()
                .filter_map(|page| {
                    prefs
                        .sections
                        .borrow()
                        .iter()
                        .find(|&&(_, index)| index == page)
                        .map(|&(section, _)| section)
                })
                .collect()
        })
    }
}
