// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window has a fixed width, in every look: it opens
//! the width and height of its `WindowSpec`, its minimum width is its width, its height shrinks
//! down to the spec's minimum height and grows again, and a window title and an app id far longer than a line
//! in the Rules tester do not widen it.
//!
//! GTK sets no maximum size on a resizable window: on X11 `WM_NORMAL_HINTS` carries only the
//! minimum, so a window manager may still widen the window. This test proves what the
//! application asks for.
//!
//! Run under the virtual display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test chrome fixed_width`. The state rejection needs a GNOME session:
//! `cargo test -p tessera-ui-adwaita --test chrome -- fixed_width::the_adwaita_window_refuses_maximize_and_fullscreen`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::support;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows};
use tessera_ui::toolkit::layout::{Size, WindowSpec};

use crate::support::{OpenPreferences, each_look, find_named, find_widget, settle_until, walk};

const SPEC: WindowSpec = WindowSpec::PREFERENCES;
const WIDTH: i32 = SPEC.width() as i32;
const HEIGHT: i32 = SPEC.height() as i32;
const MIN_HEIGHT: i32 = SPEC.min_height() as i32;

/// The window's own size: the window holds its width inside the client-side shadow of its
/// surface, which a compositor adds around it.
fn size(window: &gtk4::ApplicationWindow) -> (i32, i32) {
    (window.width(), window.height())
}

/// A window whose title and app id are far longer than any line of the window.
fn long_window() -> OpenWindows {
    let app = "org.example.".to_owned() + &"VeryLongApplicationIdentifier".repeat(12);
    OpenWindows::Listed(vec![OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class(&app),
        app_name: None,
        size: None,
        app,
        instance: String::new(),
        title: Some("Ein sehr langer Fenstertitel, der nie umbrechen will ".repeat(12)),
        placement: None,
        workspace: None,
    }])
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_keeps_its_width_and_lets_only_the_height_change() {
    if !crate::support::test_env::require_profile(
        "the_window_keeps_its_width_and_lets_only_the_height_change",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_look(|style, look| {
        let open = OpenPreferences::builder(look.clone())
            .id(&format!("fixed_width.{style}"))
            .open();
        let window = &open.window;
        settle_until("the window to be mapped", || {
            window.is_mapped() && window.width() > 0
        });
        assert_eq!(
            window.size_request(),
            (
                WIDTH + crate::chrome(window),
                MIN_HEIGHT + crate::chrome(window)
            ),
            "{style}: the minimum width is the width, the height has its own floor"
        );
        settle_until("the opening size", || size(window) == (WIDTH, HEIGHT));

        if crate::wayland() {
            // Mutter does not shrink a mapped toplevel for a default-size request. Test the
            // minimum with the real chrome before its first map instead.
            let narrow: Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook> =
                Rc::new(crate::InitiallySizedLook {
                    inner: look.clone(),
                    size: (WIDTH, 300),
                });
            let minimum = OpenPreferences::builder(narrow)
                .id(&format!("fixed_width_minimum.{style}"))
                .open();
            settle_until("the opening height to stop at its minimum", || {
                size(&minimum.window) == (WIDTH, MIN_HEIGHT)
            });
        } else {
            crate::set_content_size(window, WIDTH, 300);
            settle_until("the height to stop at its minimum", || {
                size(window) == (WIDTH, MIN_HEIGHT)
            });
        }
        if crate::wayland() {
            let tall: Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook> =
                Rc::new(crate::InitiallySizedLook {
                    inner: look.clone(),
                    size: (WIDTH, 900),
                });
            let tall_open = OpenPreferences::builder(tall)
                .id(&format!("fixed_width_tall.{style}"))
                .open();
            settle_until("the taller opening height", || {
                size(&tall_open.window) == (WIDTH, 900)
            });
        } else {
            crate::set_content_size(window, WIDTH, 900);
            settle_until("the height to grow", || size(window) == (WIDTH, 900));
        }
        // No maximum-size cap holds the window back: it took the requested height (settled above),
        // and the chrome still shows controls (the content scrolls, so its end may lie below the window).
        let root = window.clone().upcast::<gtk4::Widget>();
        let mut controls = 0;
        walk(&root, &mut |widget| {
            if widget.is_mapped() {
                controls += 1;
            }
        });
        assert!(controls > 0, "{style}: the grown window shows controls");
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_compact_window_reflows_without_a_maximum_content_cap() {
    if !crate::support::test_env::require_profile(
        "the_compact_window_reflows_without_a_maximum_content_cap",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_look(|style, look| {
        // A shorter request than the minimum opens clamped to it, on both sessions. The window
        // holds the width it opens at, so the compact width is the one it opens with.
        let narrow: Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook> =
            Rc::new(crate::InitiallySizedLook {
                inner: look.clone(),
                size: (430, 300),
            });
        let open = OpenPreferences::builder(narrow)
            .id(&format!("compact_reflow.{style}"))
            // A page longer than the compact window in every look.
            .model(|model| model.active_tab = SectionId::Layouts)
            .open();
        let window = &open.window;
        settle_until("the compact window to be mapped", || {
            window.is_mapped() && window.width() > 0
        });
        settle_until("the compact height to stop at its minimum", || {
            size(window) == (430, MIN_HEIGHT)
        });
        let root = window.clone().upcast::<gtk4::Widget>();
        // The chrome scroller is the one that scrolls: the page keeps its own still.
        let scroller = find_widget(&root, &|widget| {
            widget.is_mapped()
                && widget
                    .downcast_ref::<gtk4::ScrolledWindow>()
                    .is_some_and(|scroller| scroller.vscrollbar_policy() != gtk4::PolicyType::Never)
        })
        .and_then(|widget| widget.downcast::<gtk4::ScrolledWindow>().ok())
        .expect("the chrome scrolls the section as a whole");
        let adjustment = scroller.vadjustment();
        adjustment.set_value(adjustment.upper() - adjustment.page_size());
        settle_until("the section to scroll to its end", || {
            adjustment.value() >= adjustment.upper() - adjustment.page_size() - 1.0
        });
        // The content is taller than the compact viewport and reached by scrolling: it is
        // not clipped away by a cap.
        let view = scroller
            .child()
            .expect("the scrolled viewport has its child");
        assert!(
            adjustment.upper() > adjustment.page_size(),
            "{style}: the compact content scrolls vertically instead of being capped"
        );
        // The realized width fits the content area: narrow content never scrolls sideways.
        assert!(
            view.width() <= size(window).0,
            "{style}: the content fits the compact width"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_long_window_title_and_app_id_do_not_widen_the_window() {
    if !crate::support::test_env::require_profile(
        "a_long_window_title_and_app_id_do_not_widen_the_window",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    each_look(|style, look| {
        let open = OpenPreferences::builder(look.clone())
            .id(&format!("fixed_width_long.{style}"))
            .model(|model| model.active_tab = SectionId::Rules)
            .open_windows(long_window())
            .open();
        let window = &open.window;
        settle_until("the window to be mapped", || {
            window.is_mapped() && window.width() > 0
        });
        let tester = find_named(
            window.upcast_ref(),
            &support::rules_node(&["test", "window"]),
        )
        .unwrap_or_else(|| panic!("{style}: the Rules tester"));
        // The chosen window is the one the tester's choice shows; the choice is the tester, or
        // the control the tester holds.
        let choice = if tester.find_property("selected").is_some() {
            tester
        } else {
            support::find_widget(&tester, &|widget| {
                widget.find_property("selected").is_some()
            })
            .unwrap_or_else(|| panic!("{style}: the tester holds its choice"))
        };
        choice.set_property("selected", 0u32);
        support::settle_for(20, std::time::Duration::from_millis(10));

        let (minimum, _, _, _) = window.measure(gtk4::Orientation::Horizontal, -1);
        assert!(
            minimum <= WIDTH + crate::chrome(window),
            "{style}: the long title asks for {minimum} px, above {WIDTH} px"
        );
        assert_eq!(
            window.width(),
            WIDTH,
            "{style}: the window stays {WIDTH} px wide"
        );
    });
}

/// The width the production hold gives a window on the monitor it opens on: the nominal width
/// fitted to the monitor's work area, which on Wayland is the monitor's geometry.
fn fitted_width(window: &gtk4::ApplicationWindow) -> i32 {
    let monitor = window
        .surface()
        .and_then(|surface| WidgetExt::display(window).monitor_at_surface(&surface))
        .expect("the mapped window has a monitor");
    let area = monitor.geometry();
    let room = Size {
        width: u32::try_from(area.width()).unwrap_or(0),
        height: u32::try_from(area.height()).unwrap_or(0),
    };
    WindowSpec::PREFERENCES.fit(room).width as i32
}

/// The height of the work area of the monitor the window is on, as the production hold reads
/// it: on Wayland the work area is the monitor's geometry.
fn work_area_height(window: &gtk4::ApplicationWindow) -> i32 {
    let monitor = window
        .surface()
        .and_then(|surface| WidgetExt::display(window).monitor_at_surface(&surface))
        .expect("the mapped window has a monitor");
    monitor.geometry().height()
}

/// `WindowSpec::PREFERENCES` forbids the maximized and fullscreen states: the shared hold undoes
/// each one as soon as GTK reports it. The recorded transitions prove the request was processed,
/// not that the flag started false; the fitted width comes back and the height stays resizable.
/// GTK 4 has no maximum-size request and no live shrink of a mapped toplevel, so a drag may still
/// widen the window, and a shorter height is only the size the window opens at.
///
/// Needs the GNOME session:
/// `cargo test -p tessera-ui-adwaita --test chrome -- fixed_width::the_adwaita_window_refuses_maximize_and_fullscreen`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_window_refuses_maximize_and_fullscreen() {
    const TEST: &str = "the_adwaita_window_refuses_maximize_and_fullscreen";
    if !support::test_env::require_profile(TEST, &["gnome-wayland"]) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(support::adwaita_look())
            .id("fixed_width.states")
            .open();
        let window = &open.window;
        assert_eq!(
            window.type_().name(),
            "AdwApplicationWindow",
            "the native window is libadwaita's"
        );
        settle_until("the window to be mapped", || {
            window.is_mapped() && window.surface().is_some()
        });
        support::settle_for(30, std::time::Duration::from_millis(10));
        let width = fitted_width(window);
        assert_eq!(
            window.width(),
            width,
            "the window opens at its fitted width"
        );
        let opening_height = window.height();
        assert!(window.is_resizable(), "the height stays resizable");

        // Connected after the hold's rejection, so each request is recorded as the state GTK
        // reported before the hold undoes it.
        let maximized = Rc::new(RefCell::new(Vec::<bool>::new()));
        window.connect_maximized_notify({
            let seen = Rc::clone(&maximized);
            move |window| seen.borrow_mut().push(window.is_maximized())
        });
        let fullscreened = Rc::new(RefCell::new(Vec::<bool>::new()));
        window.connect_fullscreened_notify({
            let seen = Rc::clone(&fullscreened);
            move |window| seen.borrow_mut().push(window.is_fullscreen())
        });

        window.maximize();
        settle_until("the maximize request to reach the window", || {
            maximized.borrow().iter().any(|state| *state)
        });
        settle_until("the maximized state to be refused", || {
            !window.is_maximized() && maximized.borrow().last() == Some(&false)
        });
        settle_until("the fitted width to return", || window.width() == width);
        assert_eq!(
            window.width(),
            width,
            "the fitted width returns after the refused maximize: {:?}",
            maximized.borrow()
        );

        window.fullscreen();
        settle_until("the fullscreen request to reach the window", || {
            fullscreened.borrow().iter().any(|state| *state)
        });
        settle_until("the fullscreen state to be refused", || {
            !window.is_fullscreen() && fullscreened.borrow().last() == Some(&false)
        });
        settle_until("the fitted width to return", || window.width() == width);
        assert_eq!(
            window.width(),
            width,
            "the fitted width returns after the refused fullscreen: {:?}",
            fullscreened.borrow()
        );

        // A live height change can only grow in GTK 4: the minimum request rises and the
        // compositor honors it, while the fitted width stays. The monitor may already be full.
        let grown = (opening_height + 80).min(work_area_height(window));
        if grown > opening_height {
            window.set_size_request(width, grown);
            settle_until("the live height to grow", || size(window) == (width, grown));
        }
    });
}
