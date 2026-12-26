// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK preferences window.
//!
//! The window decides nothing. The core [`WindowController`] holds the section, the page, the
//! questions, the toast, the timers and the Escape layers; this file is its [`WindowHost`]: it
//! carries out each [`WindowCommand`] with GTK widgets and reports what the reader did as a
//! [`WindowInput`]. The page body is the tree the core's page declares, realized by
//! [`PageView`](page::PageView); the frame around the sections is the chrome of the injected
//! look ([`chrome`](super::chrome)).

mod focus;
mod header;
mod page;
mod question;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::integration::{Confirmed, INTEGRATION_POLL_INTERVAL, IntegrationJob};
use tessera_ui::preferences::change_port::{ChangePort, Reply};
use tessera_ui::preferences::navigation::{PageMemory, SectionId, build_search_index};
use tessera_ui::preferences::pages::driver::Follow;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::pages::shell::{nav_item_id, section_badges};
use tessera_ui::preferences::window_controller::{
    FolderChoice, FolderChoiceId, TimerId, WindowCommand, WindowController, WindowInput,
};
use tessera_ui::preferences::{
    AboutState, McpListenerState, OpenWindows, PreferencesChange, PreferencesModel, WindowPicker,
    WindowSession,
};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::{ChangeFailure, OpenRequest, OpenTarget, Opener, UnsupportedOpener};
use tessera_ui_tables::gtk::GnomeHig;

use self::header::PageHeader;
pub use self::page::{AREAS_ROOT_NAME, BARE_END_CLASS};
use self::page::{PageView, Post, page_application};
pub use self::question::CONSENT_DIALOG_NAME;
use self::question::Question;
use super::chrome::{
    COMPACT_SELECTOR_NAME, ChromeParts, Fitter, GtkLook, Observer, TilingState,
    refresh_section_selector,
};
use super::navigation::NavigationShell;
use super::sheet::open_layer;
use super::toast::Toasts;
use super::widgets::common::run_command_action;
use crate::peers::{COMPACT_CLASS, px};
use crate::profile::GtkProfile;

mod native;
pub use native::*;

mod build;
mod drive;

mod present;
pub use present::*;

#[cfg(test)]
pub(super) use focus::find_anchor;

thread_local! {
    /// The application of each window on screen: the window is what the tests and the launcher
    /// hold, and the registry lets them reach the application it belongs to.
    static APPS: RefCell<Vec<(glib::WeakRef<gtk4::ApplicationWindow>, Rc<App>)>> =
        const { RefCell::new(Vec::new()) };
}

/// The application the preferences window `window` belongs to.
pub(crate) fn app_of(window: &gtk4::ApplicationWindow) -> Option<Rc<App>> {
    app_in(window.upcast_ref())
}

/// [`app_of`] for any widget of the window.
fn app_in(window: &gtk4::Window) -> Option<Rc<App>> {
    APPS.with_borrow(|apps| {
        apps.iter()
            .find(|(weak, _)| {
                weak.upgrade()
                    .is_some_and(|app| app.upcast_ref::<gtk4::Window>() == window)
            })
            .map(|(_, app)| Rc::clone(app))
    })
}

/// The node the pages hang under: the window.
fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The node the pages hang under: the content of the Preferences window.
fn content_id() -> NodeId {
    window_id().child("content")
}

/// The model the window reads: the session's snapshot with what only the host knows. The diagrams
/// and pictures read `model.drawn`, so the live theme accent reaches them here, and the
/// diagnostics name the GTK the window runs on.
fn host_snapshot(snapshot: &Rc<dyn Fn() -> PreferencesModel>) -> Rc<dyn Fn() -> PreferencesModel> {
    let snapshot = Rc::clone(snapshot);
    Rc::new(move || {
        let mut model = snapshot();
        model.drawn = model
            .drawn
            .with_accent(super::style::live_accent())
            .with_accent_in_force();
        model.debug.runtime = model
            .debug
            .runtime
            .clone()
            .with_host_fact(
                "gtk",
                &format!(
                    "{}.{}.{}",
                    gtk4::major_version(),
                    gtk4::minor_version(),
                    gtk4::micro_version()
                ),
            )
            .with_ui_choice(model.debug.ui_provider.as_ref());
        model
    })
}

/// What the native window is made of and what hangs on it.
struct Ui {
    /// Not an owner: GTK owns a toplevel until `destroy`, and a strong reference here (with the
    /// application in `APPS`) would keep the window from ever being disposed, so its `destroy`
    /// signal, the one that ends this `Ui`, would never fire.
    window: glib::WeakRef<gtk4::ApplicationWindow>,
    /// The sections: one page per child, named by the id of its section.
    stack: gtk4::Stack,
    views: Vec<(SectionId, Rc<PageView>)>,
    shell: Rc<NavigationShell>,
    header: PageHeader,
    toasts: Option<Rc<Toasts>>,
    question: Rc<Question>,
    /// The chrome's own way to focus the navigation, when it hides the section list.
    focus_chrome: Rc<dyn Fn() -> bool>,
    /// The parts of the header that follow whether the session organizes windows.
    followers: Rc<RefCell<Vec<Observer>>>,
    /// The parts that refit when the window turns narrow or wide.
    fitters: Rc<RefCell<Vec<Fitter>>>,
    /// What reads the session again while a page on screen asks for it.
    tick: RefCell<Option<glib::SourceId>>,
    /// The section whose page is on screen.
    shown: Cell<Option<SectionId>>,
}

impl Ui {
    fn window(&self) -> Option<gtk4::ApplicationWindow> {
        self.window.upgrade()
    }

    /// Lays the pages and the toasts out in the narrow or wide form, and names it on the window:
    /// the rules of a look that has rows of its own read the class.
    fn show_form(&self, narrow: bool) {
        if let Some(window) = self.window() {
            if narrow {
                window.add_css_class(COMPACT_CLASS);
            } else {
                window.remove_css_class(COMPACT_CLASS);
            }
        }
        for (_, view) in &self.views {
            view.set_compact(narrow);
        }
        if let Some(toasts) = &self.toasts {
            toasts.set_narrow(narrow);
        }
    }

    fn visible(&self) -> bool {
        self.window().is_some_and(|window| window.is_visible())
    }
    fn view(&self, section: SectionId) -> Option<&Rc<PageView>> {
        self.views
            .iter()
            .find(|(listed, _)| *listed == section)
            .map(|(_, view)| view)
    }

    fn shown_view(&self) -> Option<&Rc<PageView>> {
        self.view(self.shown.get()?)
    }
}

/// The preferences window of an application: the core controller and the native host.
pub(crate) struct App {
    app: gtk4::Application,
    session: WindowSession,
    controller: RefCell<WindowController>,
    services: PreferencesServices,
    queue: RefCell<VecDeque<WindowInput>>,
    busy: Cell<bool>,
    ui: RefCell<Option<Rc<Ui>>>,
    /// The look the window is built again with, for the language change; a window presented
    /// with a borrowed look is only retexted in place.
    look: RefCell<Option<Rc<dyn GtkLook>>>,
    /// Whether the controller has put the window in its narrow form.
    narrow: Cell<bool>,
    /// A timer the controller armed: its id and the source that fires it.
    timers: RefCell<Vec<(TimerId, glib::SourceId)>>,
    /// The listener of the session the AI agents page showed last: a listener that comes or goes
    /// is news the reader hears once, not every second.
    listener: Cell<(McpListenerState, bool, tessera_settings::McpMode, u64)>,
    /// What the notices last told a screen reader, so a retry's answer is heard once.
    heard: RefCell<Option<NodeId>>,
    /// The change running behind the integration group.
    job: RefCell<Option<IntegrationJob>>,
    /// Whether the controller has asked a question that it has not closed yet.
    question_open: Cell<bool>,
    /// The last preference page the reader saw: a hidden window opens on it again.
    memory: PageMemory,
    /// How long the controller keeps the last toast it floated, and whether the command before
    /// is that toast (its timer is the one that follows).
    toast_lifetime: Cell<Option<Duration>>,
    after_toast: Cell<bool>,
    me: Weak<App>,
}

impl App {
    /// The window of `app`: it speaks the language of the snapshot until told otherwise, reads
    /// and writes through `services`, and shows its pages through `GtkProfile`.
    pub(crate) fn new(app: &gtk4::Application, services: &PreferencesServices) -> Rc<Self> {
        let model = (services.snapshot)();
        let words = Rc::new(model.localizer());
        let session = WindowSession::new(
            Rc::clone(&words),
            Rc::clone(&services.on_change),
            host_snapshot(&services.snapshot),
            NoticesState::new(Toasts::layer(), content_id(), true, false),
        )
        .with_open_windows(Rc::clone(&services.open_windows))
        .with_click_picker(services.click_picker.clone())
        .with_opener(Rc::clone(&services.opener))
        .with_sections(services.sections.clone());
        let general = model.general.clone();
        let window = Rc::new_cyclic(|me: &Weak<App>| {
            let pages = PageSet::<GtkProfile>::new(session.clone(), window_id(), content_id());
            let inbox = {
                let me = me.clone();
                Rc::new(move |input| {
                    if let Some(app) = me.upgrade() {
                        app.post(input);
                    }
                })
            };
            let controller =
                WindowController::sharing(session.shared_notices(), general.terms, words)
                    .with_pages(Box::new(pages))
                    .with_inbox(inbox);
            Self {
                app: app.clone(),
                session,
                controller: RefCell::new(controller),
                services: services.clone(),
                queue: RefCell::default(),
                busy: Cell::new(false),
                ui: RefCell::default(),
                look: RefCell::default(),
                narrow: Cell::new(false),
                timers: RefCell::default(),
                listener: Cell::new((
                    general.mcp_listener,
                    general.mcp_switch_on(),
                    general.mcp_mode,
                    general.agent_revision,
                )),
                heard: RefCell::default(),
                job: RefCell::default(),
                question_open: Cell::new(false),
                memory: PageMemory::default(),
                toast_lifetime: Cell::new(None),
                after_toast: Cell::new(false),
                me: me.clone(),
            }
        });
        // The core resolved the accent in force again (a saved user accent, a platform change):
        // the page on screen realizes again and paints it. The hub keeps its listeners for the
        // thread's life, so this one holds the window weakly.
        let me = Rc::downgrade(&window);
        tessera_ui::plugin::connect_accent_changed(move |_| {
            if let Some(app) = me.upgrade() {
                app.follow_session();
            }
        });
        window
    }

    /// The window is built again with `look` when its language changes.
    pub(crate) fn keep_look(&self, look: Rc<dyn GtkLook>) {
        *self.look.borrow_mut() = Some(look);
    }

    /// The native window, while there is one.
    pub(crate) fn window(&self) -> Option<gtk4::ApplicationWindow> {
        self.ui().and_then(|ui| ui.window())
    }

    /// The section whose page is on screen.
    pub(crate) fn shown(&self) -> SectionId {
        self.controller.borrow().shown()
    }

    fn ui(&self) -> Option<Rc<Ui>> {
        self.ui.borrow().clone()
    }

    /// Whether the keyboard focus may be taken to be on the control of `node`: it is, or it is
    /// on no other control of the page shown. A control that page does not draw (a sheet's) is
    /// taken to hold it.
    fn holds_focus(&self, node: &NodeId) -> bool {
        let Some(view) = self.ui().and_then(|ui| ui.shown_view().cloned()) else {
            return true;
        };
        let Some(widget) = view.control(node).or_else(|| view.native(node)) else {
            return true;
        };
        let page = view.widget();
        let Some(focus) = widget
            .root()
            .and_then(|root| gtk4::prelude::RootExt::focus(&root))
            .filter(|focus| focus.is_ancestor(&page))
        else {
            return true;
        };
        focus == widget || focus.is_ancestor(&widget) || widget.is_ancestor(&focus)
    }

    /// What the pages and the question report through.
    fn poster(&self) -> Post {
        let me = self.me.clone();
        Rc::new(move |input| {
            if let Some(app) = me.upgrade() {
                app.post(input);
            }
        })
    }

    /// Hands `input` to the controller: now, or after the one that is running when this comes
    /// from inside its own commands.
    pub(crate) fn post(&self, input: WindowInput) {
        self.queue.borrow_mut().push_back(input);
        if self.busy.replace(true) {
            return;
        }
        loop {
            let next = self.queue.borrow_mut().pop_front();
            let Some(input) = next else { break };
            let mut commands: Vec<WindowCommand> = Vec::new();
            if matches!(input, WindowInput::Edit(..)) {
                crate::platform::hear_anew();
            }
            // The control the reader edits is where the keyboard focus is, unless the focus is on
            // another control of the page: a window built again for a new language gives it back
            // there.
            let focused = match &input {
                WindowInput::Edit(node, _) if self.holds_focus(node) => Some(node.clone()),
                _ => None,
            };
            {
                let mut controller = self.controller.borrow_mut();
                if let Some(node) = focused {
                    controller.handle(WindowInput::Focused(node), &mut commands);
                }
                controller.handle(input, &mut commands);
            }
            for command in commands {
                self.apply(command);
            }
            self.hear();
        }
        self.busy.set(false);
    }

    /// Opens the window, on `page` when given (or the snapshot's `active_tab` when opening
    /// fresh): it is built with `look` when none is on screen.
    pub(crate) fn open(&self, look: &dyn GtkLook, page: Option<&str>) {
        self.follow_language();
        let visible = self.ui().is_some_and(|ui| ui.visible());
        let page = if visible {
            page.map(str::to_owned)
        } else {
            let last = self.ui().and(self.memory.recall());
            page.map(str::to_owned)
                .or_else(|| last.map(|section| section.id().to_owned()))
                .or_else(|| {
                    Some(
                        (self.session.snapshot_provider)()
                            .active_tab
                            .id()
                            .to_owned(),
                    )
                })
        };
        if visible {
            // A window on screen comes forward as it is, showing what changed outside it.
            self.post(WindowInput::ModelChanged);
        } else {
            self.drop_ui();
            self.build_window(look, None);
        }
        self.post(WindowInput::Open { page });
    }

    /// The window on screen reads the session again; a closed one is left alone.
    pub(crate) fn follow_session(&self) {
        if self.ui().is_some_and(|ui| ui.visible()) {
            self.post(WindowInput::ModelChanged);
        }
    }

    /// The language of the snapshot is not the one the window speaks: the controller words the
    /// window again.
    pub(crate) fn follow_language(&self) {
        let locale = (self.session.snapshot_provider)().locale;
        if self.session.spoken().locale() != locale {
            self.post(WindowInput::LanguageChanged(Rc::new(
                Localizer::with_locale(locale),
            )));
        }
    }
}

/// Keyboard shortcut Ctrl+K focuses the search entry. The key is spent only
/// when the entry took the focus: a look that hides the entry (a collapsed
/// sidebar) gets the key afterwards and brings it back. The controller
/// rides the bubble phase, so a focused shortcut recorder claims Ctrl+K first.
fn search_shortcut(
    window: &gtk4::ApplicationWindow,
    shell: &NavigationShell,
) -> gtk4::EventControllerKey {
    let key_controller = gtk4::EventControllerKey::new();
    let search = shell.search.clone();
    let design = shell.design;
    let window = window.downgrade();
    key_controller.connect_key_pressed(move |_, keyval, keycode, state| {
        if window.upgrade().is_some_and(|window| {
            starts_search(window.upcast_ref(), design, keyval, keycode, state)
        }) && search.grab_focus()
        {
            gtk4::glib::Propagation::Stop
        } else {
            gtk4::glib::Propagation::Proceed
        }
    });
    key_controller
}

/// Whether the core starts the search for this press in `window`, drawn in `design`. The state
/// comes from the core's controller and the layer over the window: a recorder that records keeps
/// the chord, and so does an open question. A recorder also claims its keys before a controller
/// of the window sees them; the guard answers for the presses that reach this point anyway.
pub fn starts_search(
    window: &gtk4::Window,
    design: tessera_ui::Design,
    keyval: gtk4::gdk::Key,
    keycode: u32,
    state: gtk4::gdk::ModifierType,
) -> bool {
    crate::peers::press_of(keyval, keycode, state).is_some_and(|stroke| {
        tessera_ui::preferences::navigation::starts_search(
            design,
            &stroke,
            app_in(window).is_some_and(|app| app.controller.borrow().recording()),
            open_layer(window).is_some(),
        )
    })
}

/// Escape in the window, wherever the focus is: the controller decides which layer answers it
/// (the question, the page, the search, the window). A controller of its own keeps the key from
/// the Ctrl+K search shortcut; both ride the default bubble phase, so a focused popover consumes
/// Escape first, and a sheet over the window answers its own Escape.
fn escape_key(
    window: &gtk4::ApplicationWindow,
    post: &Post,
    toasts: Option<std::rc::Weak<Toasts>>,
) -> gtk4::EventControllerKey {
    let escape_controller = gtk4::EventControllerKey::new();
    escape_controller.connect_key_pressed({
        let window = window.downgrade();
        let post = Rc::clone(post);
        move |_, keyval, _, modifiers| {
            let Some(window) = window.upgrade() else {
                return gtk4::glib::Propagation::Proceed;
            };
            if keyval == gtk4::gdk::Key::z
                && modifiers == gtk4::gdk::ModifierType::CONTROL_MASK
                && !gtk4::prelude::GtkWindowExt::focus(&window)
                    .is_some_and(|w| w.is::<gtk4::Editable>() || w.is::<gtk4::TextView>())
                && open_layer(window.upcast_ref()).is_none()
            {
                post(WindowInput::UndoKey {
                    button_focused: toasts
                        .as_ref()
                        .and_then(std::rc::Weak::upgrade)
                        .is_some_and(|t| t.has_focus()),
                });
                return gtk4::glib::Propagation::Stop;
            }
            if keyval == gtk4::gdk::Key::Escape {
                if !crate::peers::factory::cancel_row_drag()
                    && open_layer(window.upcast_ref()).is_none()
                {
                    post(WindowInput::Escape);
                }
                gtk4::glib::Propagation::Stop
            } else {
                gtk4::glib::Propagation::Proceed
            }
        }
    });
    escape_controller
}

/// The page of `section` realized in a view of its own, on no window, as the controller opens it:
/// the widget to put in a window of the test, and what keeps the page alive.
#[doc(hidden)]
pub fn bare_page(
    look: &dyn GtkLook,
    services: &PreferencesServices,
    section: SectionId,
) -> (Box<dyn std::any::Any>, gtk4::Widget) {
    let app = App::new(&page_application(), services);
    app.controller.borrow_mut().handle(
        WindowInput::Open {
            page: Some(section.id().to_owned()),
        },
        &mut Vec::new(),
    );
    let view = PageView::new(
        look,
        &page_application(),
        &app.session,
        &app.poster(),
        section,
    );
    if let Some(page) = app.controller.borrow().page() {
        let _ = view.render_page(
            page,
            app.controller
                .borrow()
                .finished_page()
                .expect("the page is open"),
        );
    }
    let widget = view.widget();
    (Box::new((app, view)), widget)
}
