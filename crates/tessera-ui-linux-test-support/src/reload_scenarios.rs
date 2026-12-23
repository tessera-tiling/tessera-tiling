// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service reload` does to the preferences window of a GTK-family provider.
//! The scenarios take the look as a parameter: the GTK test runs them with the plain look
//! (and libadwaita's when it loads), the libadwaita crate's test with libadwaita's.
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::{PREFERENCES_RELOADED_ACTION, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PreferencesServices};

use crate::gtk as support;
use support::{
    SentChanges, find_named, find_named_or_in_dialogs, settle, wait_until, wait_until_within,
};

/// How long a test gives the compositor to make a window the active one.
const ACTIVATION: Duration = Duration::from_secs(5);

/// Whether the display maps a replacement window without giving it the focus: X11. A Wayland
/// compositor focuses every new toplevel, so a reload leaves a window that is not the active
/// one in place until it becomes active.
fn quiet_map_is_possible() -> bool {
    gtk4::gdk::Display::default().is_some_and(|display| display.is::<gdk4_x11::X11Display>())
}

/// Waits until `window` is the active one, where the display focuses a window that maps: a
/// reload asked before that waits for it (Wayland) and builds nothing.
fn wait_active(window: &gtk4::ApplicationWindow, style: &str) {
    if quiet_map_is_possible() {
        return;
    }
    assert!(
        wait_until_within(ACTIVATION, || window.is_active()),
        "{style}: the window never became the active one"
    );
}

/// The switch of the Mouse page the scenarios watch.
const SWITCH: &str = "mouse.focus-follows-mouse";

/// The default configuration worded in `locale`.
fn model_in(locale: &str) -> PreferencesModel {
    PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale))
}

/// A configured application and the configuration it holds, as the composition root has them.
struct Provider {
    app: gtk4::Application,
    held: Rc<RefCell<PreferencesModel>>,
    /// How many preferences windows were built. Counted as windows, not snapshots: a page
    /// that follows the session takes one every second while it is on screen.
    builds: Rc<Cell<usize>>,
    /// What the window sent to the services.
    sent: SentChanges,
}

impl Provider {
    fn new(id: &str, look: Rc<dyn GtkLook>) -> Self {
        let app = support::application(format!("app.tesseratiling.test.reload.{id}"));
        let held = Rc::new(RefCell::new(model_in("en")));
        let builds = Rc::new(Cell::new(0));
        let counted = Rc::clone(&builds);
        app.connect_window_added(move |_, window| {
            if window.is::<gtk4::ApplicationWindow>() {
                counted.set(counted.get() + 1);
            }
        });
        let sent = SentChanges::default();
        let (read, chosen) = (Rc::clone(&held), Rc::clone(&held));
        configure_application_with_look(
            &app,
            look,
            held.borrow().clone(),
            PreferencesServices::new(
                Rc::new(move || read.borrow().clone()),
                // As the composition root does: a language the window asks for words the
                // next snapshot.
                {
                    let record = sent.sink();
                    Rc::new(move |change| {
                        if let PreferencesChange::SetLanguage(Some(tag)) = change {
                            *chosen.borrow_mut() = model_in(tag);
                        }
                        record(change)
                    })
                },
            ),
        );
        Self {
            app,
            held,
            builds,
            sent,
        }
    }

    /// A reload is not a choice made on a page: the window reports no change to the services.
    fn assert_nothing_sent(&self, style: &str) {
        let sent = self.sent.all();
        assert!(
            sent.is_empty(),
            "{style}: the window sent changes nobody chose on a page: {sent:?}"
        );
    }

    /// A switch of language the tray asked for reaches the services once, as that language and
    /// nothing else.
    fn assert_only_language_sent(&self, style: &str, tag: &'static str) {
        assert_eq!(
            self.sent.all(),
            [PreferencesChange::SetLanguage(Some(tag))],
            "{style}: the switch of language is sent once and nothing else is"
        );
    }

    /// The configuration the provider holds is now worded in `locale`, as after a reload that
    /// switched the language.
    fn speak(&self, locale: &str) {
        *self.held.borrow_mut() = model_in(locale);
    }

    /// The preferences window the application has, shown or hidden.
    fn window(&self) -> Option<gtk4::ApplicationWindow> {
        self.app
            .windows()
            .into_iter()
            .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
    }

    /// Opens the window on the Mouse page, as the tray's "Open Mouse" does.
    fn open_mouse(&self, style: &str) -> gtk4::ApplicationWindow {
        self.app
            .activate_action(&preferences_page_action(SectionId::Mouse), None);
        assert!(wait_until(|| self.window().is_some()), "no window opened");
        settle();
        let window = self.window().expect("the page action opened a window");
        wait_active(&window, style);
        window
    }

    fn reload(&self) {
        assert!(
            self.app
                .lookup_action(PREFERENCES_RELOADED_ACTION)
                .is_some(),
            "the provider did not register the reload action"
        );
        self.app.activate_action(PREFERENCES_RELOADED_ACTION, None);
        settle();
    }
}

fn switch_of(window: &gtk4::ApplicationWindow) -> bool {
    find_named(window.upcast_ref(), SWITCH)
        .unwrap_or_else(|| panic!("the window has no {SWITCH}"))
        .property::<bool>("active")
}

/// The page the window shows: the section its stack is on.
fn shown_page(window: &gtk4::ApplicationWindow) -> Option<String> {
    support::section_stack(window.upcast_ref())
        .visible_child_name()
        .map(|name| name.to_string())
}

/// With no window the action is answered and nothing opens; a window the reader closed stays
/// closed and is not rebuilt.
pub fn a_reload_is_answered_and_opens_no_window_by_itself(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("closed.{style}"), look);

    provider.reload();
    assert!(
        provider.window().is_none(),
        "{style}: a reload opened a window"
    );
    assert_eq!(provider.builds.get(), 0, "{style}: a reload built a window");

    let window = provider.open_mouse(style);
    let built = provider.builds.get();
    window.close();
    settle();
    provider.reload();
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: a reload replaced the closed window"
    );
    assert!(
        !window.is_visible(),
        "{style}: a reload showed the closed window"
    );
    assert_eq!(
        provider.builds.get(),
        built,
        "{style}: a reload rebuilt the closed window"
    );
    window.destroy();
}

/// An open window shows the reloaded value, on the page and at the size it had.
pub fn a_reload_shows_the_reloaded_value_on_the_page_the_window_is_on(
    style: &str,
    look: Rc<dyn GtkLook>,
) {
    let provider = Provider::new(&format!("open.{style}"), look);
    let window = provider.open_mouse(style);
    window.set_default_size(
        i32::try_from(WindowSpec::PREFERENCES.width()).expect("window width fits i32"),
        800,
    );
    settle();
    assert!(
        wait_until(|| window.is_active()),
        "{style}: the preferences window did not become active before reload"
    );
    let content_before = (window.width(), window.height());
    let surface_before = window.surface().expect("mapped").width();
    let shadow = window.surface_transform().0 as i32;
    let before = switch_of(&window);

    provider.held.borrow_mut().mouse.focus_follows_mouse = !before;
    provider.reload();

    let rebuilt = provider.window().expect("the window is still open");
    assert!(
        rebuilt.is_visible(),
        "{style}: the rebuilt window is not shown"
    );
    assert_eq!(
        switch_of(&rebuilt),
        !before,
        "{style}: the open page still shows the old value"
    );
    assert_eq!(
        shown_page(&rebuilt).as_deref(),
        Some(SectionId::Mouse.id()),
        "{style}: the reload moved the window off its page"
    );
    assert_eq!(
        content_before.0,
        i32::try_from(WindowSpec::PREFERENCES.width()).expect("window width fits i32"),
        "{style}: the content opens at the width of its spec"
    );
    assert_eq!(
        surface_before,
        content_before.0 + 2 * shadow,
        "{style}: the surface includes the client-side shadow"
    );
    assert_eq!(
        rebuilt.width(),
        content_before.0,
        "{style}: the reload changed the content width"
    );
    rebuilt.destroy();
}

/// A reload alone builds no window (the open one reads the session where it stands); a reload
/// that also switched the language (it is recorded before the action runs) builds the window
/// once, and the rebuilt window speaks the new language.
pub fn a_reload_that_switches_the_language_rebuilds_once(style: &str, look: Rc<dyn GtkLook>) {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    let provider = Provider::new(&format!("language.{style}"), look);
    let window = provider.open_mouse(style);
    assert_eq!(
        window.title().as_deref(),
        Some(english.text("ui-preferences-title").as_str()),
        "{style}: the window opens in English"
    );

    let before = provider.builds.get();
    provider.reload();
    assert_eq!(
        provider.builds.get(),
        before,
        "{style}: a reload alone built a window"
    );
    assert_eq!(
        provider.window().as_ref(),
        Some(&window),
        "{style}: a reload alone replaced the window"
    );

    let before = provider.builds.get();
    provider.speak("pt-BR");
    settle();
    provider.reload();

    assert_eq!(
        provider.builds.get() - before,
        1,
        "{style}: the switch and the reload built the window more than once"
    );
    let rebuilt = provider.window().expect("the window is still open");
    assert_ne!(rebuilt, window, "{style}: the old window was kept");
    assert_eq!(
        rebuilt.title().as_deref(),
        Some(portuguese.text("ui-preferences-title").as_str()),
        "{style}: the rebuilt window does not speak the new language"
    );
    provider.assert_nothing_sent(style);
    rebuilt.destroy();
}

/// A reload that an outside command triggered does not take the focus from the window the
/// reader is in: the preferences window shows the reloaded value where it stands and is not
/// brought forward.
pub fn a_reload_does_not_take_the_focus(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("focus.{style}"), look);
    let preferences = provider.open_mouse(style);
    let before = switch_of(&preferences);
    let other = gtk4::Window::builder()
        .application(&provider.app)
        .title("Reload focus probe")
        .build();
    other.present();
    assert!(
        wait_until(|| other.is_active() && !preferences.is_active()),
        "{style}: the probe window did not take the focus"
    );

    provider.held.borrow_mut().mouse.focus_follows_mouse = !before;
    provider.reload();
    support::settle_reload();

    let shown = provider.window().expect("the window is still open");
    assert_eq!(
        shown, preferences,
        "{style}: the reload replaced the window"
    );
    assert!(
        other.is_active(),
        "{style}: the reload took the focus from the window the reader is in"
    );
    assert!(
        shown.is_visible() && !shown.is_active(),
        "{style}: the reload brought the preferences window forward"
    );
    assert_eq!(
        switch_of(&shown),
        !before,
        "{style}: the window that was not focused did not show the reloaded value"
    );
    other.destroy();
    shown.destroy();
}

mod dialogs;
pub use dialogs::*;

/// A single open header follows recovery and a subsequent window system stop.
pub fn a_reload_updates_the_organization_header(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("organization.{style}"), look);
    provider.held.borrow_mut().tiling_enabled = false;
    provider.held.borrow_mut().configuration_fault =
        Some(tessera_ui::preferences::ConfigurationFault {
            title: "Broken file".into(),
            code: None,
            reason: "Invalid value".into(),
        });
    let window = provider.open_mouse(style);
    let english = Localizer::with_locale("en");
    let check = |active, id| {
        let switch = find_named(window.upcast_ref(), "application.tiling").unwrap();
        assert_eq!(switch.property::<bool>("active"), active, "{style}");
        assert_eq!(switch.is_sensitive(), active, "{style}");
        let label = find_named(window.upcast_ref(), "application.tiling-state").unwrap();
        assert_eq!(
            label.property::<String>("label"),
            english.text(id),
            "{style}"
        );
    };
    check(false, "ui-config-paused");
    provider.held.borrow_mut().configuration_fault = None;
    provider.held.borrow_mut().tiling_enabled = true;
    provider.reload();
    check(true, "ui-header-tiling-on");
    provider.held.borrow_mut().tiling_enabled = false;
    provider.held.borrow_mut().stopped = true;
    provider.reload();
    check(false, "ui-config-stopped");
    assert_eq!(provider.builds.get(), 1);
    provider.assert_nothing_sent(style);
}
