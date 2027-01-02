// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit half of the window, built only on macOS: the native views, the thread-local
//! window of the process and the calls that carry out the controller's commands.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Duration;

use crate::preferences::navigation::{Item, Results};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSColor, NSControlSize, NSTextField, NSView, NSViewController};
use objc2_foundation::{NSInteger, NSString};
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::{ControlId, Edit, change_for};
use tessera_ui::preferences::navigation::{NavigationSearch, SearchIndex, SectionId};
use tessera_ui::preferences::pages::dialogs;
use tessera_ui::preferences::pages::driver::PageRenderer;
use tessera_ui::preferences::pages::nav;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::pages::shell_state::ShellState;
use tessera_ui::preferences::window_controller::{
    TimerId, WindowCommand, WindowController, WindowInput,
};
use tessera_ui::preferences::{DiagnosticsState, PreferencesModel};
use tessera_ui::stacking::Presentation;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Size, WindowSpec};
use tessera_ui::toolkit::names::Text;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_tables::macos::AppKitTable;

use super::{ACCESSIBILITY_PANE, ChangePort, Listing, PrefsHost, listing_of_model, shell_tree};
use crate::peers::AppKitFactory;
use crate::preferences::permission::SystemPermission;
use crate::preferences::permission::view::{PermissionPanel, permission_page};
use crate::preferences::render::{PageView, Post, sheet_of};
use crate::preferences::toast::Toast;
use crate::preferences::widgets::rows::{self as controls};
use crate::preferences::widgets::scroll::{page_view, scrollable};
use crate::preferences::widgets::secondary_label;
use crate::preferences::widgets::stack::{Axis, stack};
use crate::preferences::widgets::{
    Anchor, Button, Popup, SearchBox, SearchKeys, Sidebar, SidebarRow, Toggle, Window,
    close_column, focus_view, frame_content, heading_with_level, line_label, pin_below,
    place_inset, popup, reorder_arrow, search_box_hinted, selected_index, set_accessibility_label,
    set_text, set_toggled, shortcut_button, sidebar_header_width, titlebar_strip, toggle, view,
};

mod build;
pub mod harness;
mod permission_poll;
mod search;

use super::{header_switch, organization_line};
use build::*;
use permission_poll::*;
use search::*;

mod facts;
mod picks;
pub(crate) fn history_input(input: WindowInput) {
    picks::post(input);
}
pub(crate) fn undo_key(window: &objc2_app_kit::NSWindow) {
    let responder = window.firstResponder();
    let focus = responder.as_ref().and_then(|r| r.downcast_ref::<NSView>());
    let button_focused = PREFS
        .with(|prefs| {
            let prefs = prefs.try_borrow().ok()?;
            Some(prefs.as_ref()?.toast.contains_focus(focus?))
        })
        .unwrap_or(false);
    history_input(WindowInput::UndoKey { button_focused });
}
/// Hands the core Option with an arrow on a row the reader puts in order, or on a control in it.
/// Answers whether the key was one.
pub(crate) fn order_key(event: &objc2_app_kit::NSEvent) -> bool {
    if event.r#type() != objc2_app_kit::NSEventType::KeyDown {
        return false;
    }
    let Some(arrow) = reorder_arrow(event.keyCode(), event.modifierFlags()) else {
        return false;
    };
    let row = PREFS.with(|prefs| {
        let prefs = prefs.try_borrow().ok()?;
        let mounted = prefs.as_ref()?.mounted.try_borrow().ok()?;
        mounted.as_ref()?.view.focused_order_row()
    });
    let Some(node) = row else {
        return false;
    };
    picks::post(WindowInput::Reorder { node, arrow });
    true
}
pub(crate) fn can_undo() -> bool {
    APP.with_borrow(|app| {
        app.as_ref()
            .is_some_and(|app| app.controller.try_borrow().is_ok_and(|c| c.can_undo()))
    })
}
pub use facts::*;
pub(crate) use picks::*;

mod drive;
mod hold;
pub(crate) use hold::follow_undo;
mod folder;
mod question;
#[cfg(all(target_os = "macos", debug_assertions))]
pub use build::take_page_refits_for_test;
#[cfg(target_os = "macos")]
pub use folder::{folder_choice_for_test, folder_panel_for_test, folder_path_for_test};

/// What the title bar owns: the anchors of its controls, the organization switch and the
/// shortcut button that focuses the search.
pub(super) struct Parts {
    pub anchors: Vec<(String, Retained<NSView>)>,
    pub _buttons: Vec<Button>,
    /// The organization switch of the title bar and the line beside it.
    pub _header: Option<(Toggle, Retained<NSTextField>)>,
}

/// The native window and what hangs on it.
pub(super) struct Prefs {
    pub window: Window,
    pub kit: PageKit,
    /// The page shown, when a section is.
    pub mounted: RefCell<Option<Mounted>>,
    /// The section shown; `None` on the permissions page.
    pub shown: Cell<Option<SectionId>>,
    /// Title of each page, kept for VoiceOver in the header of the content.
    pub heads: RefCell<Vec<String>>,
    /// Window title of each page: the localized section title.
    pub titles: RefCell<Vec<String>>,
    /// Names of the offered pages in the compact selector.
    pub picker_titles: RefCell<Vec<String>>,
    pub head_title: Retained<NSTextField>,
    /// Index of each section's page.
    pub sections: RefCell<Vec<(SectionId, usize)>>,
    pub permission_page: PermissionPanel,
    pub permission_scroller: Retained<NSView>,
    pub parts: Parts,
    pub sidebar: Sidebar,
    pub search: SearchBox,
    pub results: Results,
    pub search_state: Rc<RefCell<NavigationSearch>>,
    /// The pop-up that names the sections in the compact form, where the sidebar is gone.
    pub section_picker: Option<Popup>,
    pub picker_label: Option<Retained<NSTextField>>,
    /// What the search looks through: worded in the language the window speaks.
    pub search_index: Rc<RefCell<SearchIndex>>,
    pub _views: Vec<Retained<NSView>>,
    /// The Accessibility grant the permissions page shows: the host's, which outlives the
    /// window so a withdrawn grant stays withdrawn.
    pub permission: SystemPermission,
    pub toast: Rc<Toast>,
    pub compact: bool,
}

impl Prefs {
    /// The index of the page the window shows.
    pub(super) fn shown_index(&self) -> usize {
        super::plan::shown_index(self.shown.get(), &self.sections.borrow())
    }

    /// The organization switch, its line and the line of the granted permissions page follow the
    /// model and the grant.
    pub(super) fn follow_model(&self, words: &Localizer, model: &PreferencesModel) {
        if self
            .permission
            .borrow_mut()
            .set_tiling(model.tiling_enabled)
        {
            self.permission_page.render(self.permission.borrow().page());
        }
        let missing = self.permission.borrow().listed();
        if let Some((switch, state)) = &self.parts._header
            && let Some(header) = header_switch(words, model.tiling_enabled, missing)
        {
            organization_switch(switch.view(), &header);
            if let Some(message) =
                tessera_ui::preferences::PreferencesWindowPolicy::allowed_organization_warning(
                    missing,
                    model.organization_warning(),
                )
            {
                switch.view().setEnabled(false);
                set_text(state, &words.text(message));
                return;
            }
            organization_state(
                state,
                words,
                model.tiling_enabled,
                missing,
                model.window_lists_unreadable,
                model.welcome.is_some(),
                model.permission_pane,
            );
        }
    }
}

thread_local! {
    /// Keeps the window and its views alive: a closed-by-user window stays reusable. The one
    /// preferences window of the process.
    static PREFS: RefCell<Option<Prefs>> = const { RefCell::new(None) };
    /// The one application of the window: the controller and what it needs to run.
    static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
    /// Whether the permission poll timer was started (one timer per process).
    static POLLING: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn work_area_width() -> Option<u32> {
    APP.with_borrow(|app| app.as_ref().and_then(|app| app.host.work_area_width.get()))
}

/// The window node the pages hang under.
fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// Something the funnel runs in order with the inputs of the window.
enum Task {
    Input(Box<WindowInput>),
    Listed(bool),
}

/// A timer the controller armed: its id and the native timer.
struct Armed {
    id: TimerId,
    pending: crate::platform::runloop::Pending,
}

/// The preferences window of the process: the core controller and the native host.
pub(crate) struct App {
    pub(super) host: PrefsHost,
    pub(super) ctx: controls::Context,
    controller: RefCell<WindowController>,
    queue: RefCell<VecDeque<Task>>,
    busy: Cell<bool>,
    presentation: Cell<Presentation>,
    timers: RefCell<Vec<Armed>>,
    /// How long the last toast the window showed was armed for.
    toast_lifetime: Cell<Option<Duration>>,
    /// Whether the command before was the toast (its timer is the one that follows).
    after_toast: Cell<bool>,
    question: RefCell<Option<Realizer<AppKitFactory>>>,
    question_open: Cell<bool>,
    folder_sheet: RefCell<Option<folder::FolderSheet>>,
    /// The form the controller asked for: narrow or wide; none yet.
    form: Cell<Option<bool>>,
    /// Native tests: the window is made transparent and click-through when it shows.
    invisible: Cell<bool>,
    me: Weak<App>,
}

impl App {
    /// The application of the window: it speaks `localizer` until told otherwise, reads and
    /// writes through `host`, and shows its pages through `AppKitProfile`.
    pub(crate) fn new(host: PrefsHost, localizer: &Localizer) -> Rc<Self> {
        let words = Rc::new(Localizer::with_locale(localizer.locale()));
        let ctx = controls::context(
            Rc::clone(&words),
            Rc::clone(&host.on_change),
            Rc::clone(&host.snapshot),
        )
        .with_open_windows(Rc::clone(&host.open_windows))
        .with_click_picker(host.click_picker.clone())
        .with_opener(Rc::clone(&host.opener))
        .with_sections(host.sections.clone());
        let terms = (host.snapshot)().general.terms;
        let app = Rc::new_cyclic(|me: &Weak<App>| {
            let pages = PageSet::<crate::profile::AppKitProfile>::new(
                ctx.clone(),
                window_id(),
                controls::content_id(),
            )
            // The keys of the main menu answer in every app: the page refuses them first.
            .with_reserved(Rc::new(
                tessera_ui::toolkit::recorder::ShortcutCaptureMachine::app_menu_chord,
            ));
            let inbox = {
                let me = me.clone();
                Rc::new(move |input| {
                    if let Some(app) = me.upgrade() {
                        app.post(input);
                    }
                })
            };
            let controller =
                WindowController::sharing(ctx.shared_notices(), terms, Rc::clone(&words))
                    .with_pages(Box::new(pages))
                    .with_inbox(inbox);
            App {
                host,
                ctx,
                controller: RefCell::new(controller),
                queue: RefCell::default(),
                busy: Cell::new(false),
                presentation: Cell::new(Presentation::user_requested()),
                timers: RefCell::default(),
                toast_lifetime: Cell::new(None),
                after_toast: Cell::new(false),
                question: RefCell::default(),
                question_open: Cell::new(false),
                folder_sheet: RefCell::default(),
                form: Cell::new(None),
                invisible: Cell::new(false),
                me: me.clone(),
            }
        });
        APP.set(Some(Rc::clone(&app)));
        app
    }

    /// What the pages and sheets report through.
    fn poster(&self) -> Post {
        let me = self.me.clone();
        Rc::new(move |input| {
            if let Some(app) = me.upgrade() {
                app.post(input);
            }
        })
    }

    /// Hands `input` to the controller: now, or after the one that is running when this
    /// comes from inside its own commands.
    pub(crate) fn post(&self, input: WindowInput) {
        self.run_task(Task::Input(Box::new(input)));
    }

    /// Opens the window, on `page` when given, as `presentation` asks.
    pub(crate) fn open(&self, page: Option<&str>, presentation: Presentation) {
        self.presentation.set(presentation);
        self.follow_language();
        // The grant now: the shell lists the permissions page only while it is missing.
        self.host.permission.borrow_mut().refresh();
        let listed = self.host.permission.borrow().listed();
        self.run_task(Task::Listed(listed));
        let width = fitted_size(self.mtm(), self.host.work_area_width.get()).width;
        self.post(WindowInput::Width(width));
        self.post(WindowInput::Open {
            page: page.map(str::to_owned),
        });
    }

    /// The reload replaces what the hits of the search lead to: they go with the old page.
    pub(crate) fn hide_hits(&self) {
        self.with_prefs(|prefs| prefs.results.hide());
    }

    /// Whether the window is open: nothing is asked of a window that is not.
    pub(crate) fn is_open(&self) -> bool {
        self.controller.borrow().is_open()
    }

    fn mtm(&self) -> MainThreadMarker {
        MainThreadMarker::new().expect("the preferences window lives on the main thread")
    }

    fn with_prefs<R>(&self, f: impl FnOnce(&Prefs) -> R) -> Option<R> {
        PREFS.with_borrow(|prefs| prefs.as_ref().map(f))
    }

    /// Builds the window anew, in the form asked for, selecting `shown` (the controller's
    /// own section when none).
    fn build_window(&self, shown: Option<Option<SectionId>>) {
        let mtm = self.mtm();
        // Outside any borrow of `PREFS`: closing ends the editing of a text box.
        let old = PREFS.take();
        if let Some(old) = &old {
            // The controller stays open across the rebuild: a close reported here would end its page.
            old.window.native().setDelegate(None);
            self.end_folder_sheet();
            old.window.close();
        }
        drop(old);
        let words = self.ctx.spoken();
        let model = (self.host.snapshot)();
        let (listing, selected) = {
            let controller = self.controller.borrow();
            let shell = controller.shell();
            let listing = listing_of_model(shell, &model, &words);
            let selected = match shown {
                Some(None) => listing.sections.len(),
                Some(Some(section)) => listing.position(section.id()).unwrap_or(0),
                None if shell.permission_open() => listing.sections.len(),
                None => listing.position(shell.shown().id()).unwrap_or(0),
            };
            (listing, selected)
        };
        let prefs = build(
            listing,
            &self.ctx,
            &words,
            &model,
            (
                selected,
                self.form.get().unwrap_or(false),
                &self.host.permission,
            ),
            mtm,
            fitted_size(mtm, self.host.work_area_width.get()),
        );
        PREFS.set(Some(prefs));
    }

    /// Builds the window when none is on screen and brings it to the front.
    fn present(&self) {
        let open = self
            .with_prefs(|prefs| prefs.window.is_open())
            .unwrap_or(false);
        if !open {
            self.build_window(None);
        }
        self.with_prefs(|prefs| {
            // A window in the Dock comes back with the page it holds.
            if prefs.window.is_miniaturized() {
                prefs.window.native().deminiaturize(None);
            }
            if self.presentation.get().activates() {
                prefs.window.show_in_front();
            } else {
                prefs.window.show();
            }
            if self.invisible.get() {
                prefs.window.native().setAlphaValue(0.0);
                prefs.window.native().setIgnoresMouseEvents(true);
            }
            refresh_permission_page(prefs);
        });
        start_permission_poll();
    }

    /// Shows the page of `section` (the permissions page for `None`): a fresh view of the
    /// page the controller holds in the pane, the sidebar row and the titles that follow.
    fn show(&self, section: Option<SectionId>) {
        let mtm = self.mtm();
        let post = self.poster();
        PREFS.with_borrow(|prefs| {
            let Some(prefs) = prefs else { return };
            prefs.shown.set(section);
            self.refresh_navigation(prefs);
            // Outside the borrow of the old page: dropping its sheets reports back.
            let old = prefs.mounted.borrow_mut().take();
            if let Some(mut old) = old {
                old.view.end_sheets();
                old.scroller.removeFromSuperview();
            }
            match section {
                Some(section) => {
                    let mut page = PageView::new(&self.ctx, &post, section, prefs.compact, mtm);
                    if let Some(shown) = self.controller.borrow().page() {
                        let _ = page.render_page(
                            shown,
                            self.controller
                                .borrow()
                                .finished_page()
                                .expect("the page is open"),
                        );
                    }
                    let mounted = mount(&prefs.kit, page, section, mtm);
                    prefs.permission_scroller.setHidden(true);
                    *prefs.mounted.borrow_mut() = Some(mounted);
                }
                None => {
                    prefs.permission_scroller.setHidden(false);
                    refresh_permission_page(prefs);
                }
            }
            let index = prefs.shown_index();
            prefs.sidebar.select_page(index);
            if let Some(picker) = &prefs.section_picker
                && let Ok(index) = NSInteger::try_from(index)
            {
                picker.view().selectItemAtIndex(index);
            }
            if let Some(title) = prefs.titles.borrow().get(index) {
                prefs.window.set_title(title);
            }
            if let Some(title) = prefs.heads.borrow().get(index) {
                set_text(&prefs.head_title, title);
            }
        });
    }

    /// Brings the peers of the page shown to the tree the controller's page declares now.
    fn render(&self) {
        PREFS.with_borrow(|prefs| {
            let Some(prefs) = prefs else { return };
            // The permissions page is none of the controller's pages: it has no peers here.
            let controller = self.controller.borrow();
            if let Some(page) = controller.page()
                && let Some(mounted) = prefs.mounted.borrow_mut().as_mut()
            {
                let _ = mounted
                    .view
                    .render_page(page, controller.finished_page().expect("the page is open"));
            }
            // As in `mount`: a picture this built asks for a frame at once, so it takes its width now.
            prefs.kit.content.layoutSubtreeIfNeeded();
            // The organization switch of the title bar follows what the session holds.
            prefs.follow_model(&self.ctx.spoken(), &(self.host.snapshot)());
            self.refresh_navigation(prefs);
        });
    }

    /// Keep the picker, search hits and sidebar on the same snapshot.
    fn refresh_navigation(&self, prefs: &Prefs) {
        let words = self.ctx.spoken();
        let model = (self.host.snapshot)();
        let listing = {
            let controller = self.controller.borrow();
            listing_of_model(controller.shell(), &model, &words)
        };
        let index = crate::preferences::pages::search_index(&words, &model);
        if *prefs.search_index.borrow() != index {
            prefs.search_index.replace(index);
            use tessera_ui::preferences::navigation::{SearchPopupUpdate, SearchPresentation};
            match SearchPresentation::update_popup(
                prefs.results.visible(),
                prefs.results.has_keys(),
                prefs.compact,
            ) {
                SearchPopupUpdate::Keep => {}
                SearchPopupUpdate::Refresh => search::refresh_results(prefs, self.mtm(), &self.ctx),
                SearchPopupUpdate::Hide => prefs.results.hide(),
            }
        }
        if !prefs.sidebar.shows_rows(&listing.rows) {
            Self::update_listing(prefs, &words, listing);
        }
    }
}

pub(crate) fn arrange_first() {
    use tessera_ui::preferences::{PreferencesChange, WelcomePress};
    if let Some(app) = APP.with_borrow(Clone::clone) {
        let _ = (app.host.on_change)(PreferencesChange::PressWelcome(WelcomePress::Arrange));
    }
}
