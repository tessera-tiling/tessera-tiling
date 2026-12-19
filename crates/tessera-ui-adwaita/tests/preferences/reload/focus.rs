// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera service reload` while the preferences window is not the one the reader is in.
//!
//! A Wayland compositor gives the focus to every new toplevel that carries no activation token
//! (mutter does, whatever the client maps it with), so rebuilding a window the reader is not in
//! would steal the focus from the window they are in. The window controller refreshes the open
//! window in place on `PREFERENCES_RELOADED_ACTION`: no replacement window is built or mapped,
//! the reader's window keeps the focus on both X11 and Wayland, and the reloaded value shows on
//! the page it was on.
//!
//! Needs a display: the `x11` or `gnome-wayland` live session runs `cargo test -p
//! tessera-ui-adwaita --test preferences reload::focus -- --ignored --test-threads=1`. A step
//! whose precondition the session cannot give (no window ever becomes the active one without a
//! keyboard on the seat) prints `UNRUN` and is not a pass.

use crate::support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::{PREFERENCES_RELOADED_ACTION, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PreferencesServices};

use crate::support::{find_named, section_stack, settle, wait_until, wait_until_within};

const SWITCH: &str = "mouse.focus-follows-mouse";

fn switch_of(window: &gtk4::ApplicationWindow) -> bool {
    find_named(window.upcast_ref(), SWITCH)
        .unwrap_or_else(|| panic!("the window has no {SWITCH}"))
        .property::<bool>("active")
}

/// A configured application, its mutable model, and how many preferences windows it has built.
struct Provider {
    app: gtk4::Application,
    held: Rc<RefCell<PreferencesModel>>,
    builds: Rc<Cell<usize>>,
}

impl Provider {
    fn new(id: &str, look: Rc<dyn GtkLook>) -> Self {
        let app = support::application(format!("app.tesseratiling.test.reload.focus.{id}"));
        let held = Rc::new(RefCell::new(PreferencesModel::from_config(
            Settings::default(),
            &crate::support::en_localizer(),
        )));
        let builds = Rc::new(Cell::new(0));
        let counted = Rc::clone(&builds);
        app.connect_window_added(move |_, window| {
            if window.is::<gtk4::ApplicationWindow>() {
                counted.set(counted.get() + 1);
            }
        });
        let read = Rc::clone(&held);
        configure_application_with_look(
            &app,
            look,
            held.borrow().clone(),
            PreferencesServices::new(Rc::new(move || read.borrow().clone()), Rc::new(|_| Ok(()))),
        );
        Self { app, held, builds }
    }

    fn window(&self) -> Option<gtk4::ApplicationWindow> {
        self.app
            .windows()
            .into_iter()
            .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
    }

    fn open(&self) -> gtk4::ApplicationWindow {
        self.app
            .activate_action(&preferences_page_action(SectionId::Mouse), None);
        assert!(wait_until(|| self.window().is_some()), "no window opened");
        settle();
        self.window().expect("the page action opened a window")
    }

    fn reload(&self) {
        self.app.activate_action(PREFERENCES_RELOADED_ACTION, None);
        settle();
    }
}

/// Opens the window and puts it where it is not the active one, with a probe window of the
/// application in front of it. The probe holds the focus when the session gives a window the
/// focus at all (the returned flag); a session with no keyboard on the seat leaves every window
/// inactive, which is the same state for the window under test. `None` when the window itself
/// stays the active one.
fn open_unfocused(
    provider: &Provider,
    style: &str,
) -> Option<(gtk4::ApplicationWindow, gtk4::Window, bool)> {
    let preferences = provider.open();
    let probe = gtk4::Window::builder()
        .application(&provider.app)
        .title("Reload focus probe")
        .build();
    probe.present();
    let probe_active = wait_until_within(Duration::from_secs(3), || {
        probe.is_active() && !preferences.is_active()
    });
    if !probe_active && preferences.is_active() {
        println!("UNRUN {style}: the preferences window cannot be made inactive here");
        probe.destroy();
        preferences.destroy();
        return None;
    }
    Some((preferences, probe, probe_active))
}

fn each_look(scenario: fn(&str, Rc<dyn GtkLook>)) {
    crate::support::synced(move || {
        for (style, look) in support::looks() {
            scenario(style, look);
        }
    });
}

/// With the window not active, a reload refreshes it in place without building or mapping any
/// replacement window: the reader's window keeps the focus and the reloaded value shows on the
/// page.
fn a_reload_does_not_map_a_window_the_compositor_would_focus(style: &str, look: Rc<dyn GtkLook>) {
    let provider = Provider::new(&format!("map.{style}"), look);
    let Some((preferences, probe, probe_active)) = open_unfocused(&provider, style) else {
        return;
    };
    let before_builds = provider.builds.get();
    let before_value = switch_of(&preferences);
    provider.held.borrow_mut().mouse.focus_follows_mouse = !before_value;

    provider.reload();
    support::pump_for(Duration::from_millis(500));

    assert!(
        !probe_active || probe.is_active(),
        "{style}: the reload took the focus from the window the reader is in"
    );
    let shown = provider.window().expect("the window is still open");
    assert_eq!(
        shown, preferences,
        "{style}: the reload mapped a replacement window"
    );
    assert_eq!(
        provider.builds.get(),
        before_builds,
        "{style}: the reload built a new window"
    );
    assert!(
        !shown.is_active(),
        "{style}: the reload brought the preferences window forward"
    );
    assert_eq!(
        switch_of(&shown),
        !before_value,
        "{style}: the unfocused window did not show the reloaded value"
    );
    probe.destroy();
    shown.destroy();
}

/// Once the reader's window closes after an unfocused reload, the preferences window stays on its
/// page with the reloaded value and builds no replacement when it becomes active again.
fn the_reloaded_window_stays_on_its_page_when_it_becomes_active(
    style: &str,
    look: Rc<dyn GtkLook>,
) {
    let provider = Provider::new(&format!("wait.{style}"), look);
    let Some((preferences, probe, _)) = open_unfocused(&provider, style) else {
        return;
    };
    let before_builds = provider.builds.get();
    let before_value = switch_of(&preferences);
    provider.held.borrow_mut().mouse.focus_follows_mouse = !before_value;

    provider.reload();
    support::pump_for(Duration::from_millis(300));
    assert_eq!(
        provider.window().as_ref(),
        Some(&preferences),
        "{style}: the reload replaced a window that is not active"
    );

    // The reader's window goes away: the focus falls to the preferences window.
    probe.destroy();
    support::pump_for(Duration::from_millis(300));
    let shown = provider.window().expect("the window is still open");
    assert_eq!(
        shown, preferences,
        "{style}: becoming active replaced the reloaded window"
    );
    assert_eq!(
        provider.builds.get(),
        before_builds,
        "{style}: becoming active built a new window"
    );
    assert_eq!(
        section_stack(shown.upcast_ref())
            .visible_child_name()
            .as_deref(),
        Some(SectionId::Mouse.id()),
        "{style}: the reloaded window moved off its page"
    );
    assert_eq!(
        switch_of(&shown),
        !before_value,
        "{style}: the reloaded window lost the reloaded value"
    );
    shown.destroy();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reload_does_not_map_a_window_the_compositor_would_focus_in_every_look() {
    each_look(a_reload_does_not_map_a_window_the_compositor_would_focus);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_reloaded_window_stays_on_its_page_when_it_becomes_active_in_every_look() {
    each_look(the_reloaded_window_stays_on_its_page_when_it_becomes_active);
}
