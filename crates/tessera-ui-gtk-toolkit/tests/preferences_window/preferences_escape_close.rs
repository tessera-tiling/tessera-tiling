// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape closes the preferences window through its key controller.
//! Each assertion reads state back from the built window, so it
//! fails when the controller or its handler is removed.
//!
//! The widget tests need a display:
//! `xvfb-run -a cargo test -p tessera-ui-gtk --test preferences_window preferences_escape_close::`.

use crate::support;

use crate::support::{find_typed, focus_is_inside};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::settle;

/// The open preferences window, drawn with the desktop GTK look in English.
fn preferences_window(suffix: &str) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_escape.{suffix}"
    ));

    let model = PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
    let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
    window.present();
    settle();

    (app, window)
}

/// Escape reaches the handler the window installs: exactly one key
/// controller claims the key, and the window takes the hide path the
/// close button uses.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_hides_the_window_through_its_key_controller() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("escape");
        assert!(window.is_visible(), "the preferences window starts open");

        let claiming = support::press_key(
            &window,
            gtk4::gdk::Key::Escape,
            gtk4::gdk::ModifierType::empty(),
        );

        assert_eq!(
            claiming, 1,
            "exactly one key controller must claim Escape: the close handler"
        );
        assert!(
            !window.is_visible(),
            "Escape must hide the window like the close button"
        );
        window.destroy();
    });
}

/// `Ctrl+K` (both lowercase `k` and uppercase `K`) reaches the shortcut
/// controller the window installs: exactly one key controller claims the
/// chord, and focus moves from another widget into the search entry.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ctrl_k_focuses_the_search_entry_through_its_key_controller() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("ctrl_k");
        let root = window.upcast_ref::<gtk4::Widget>();
        let search: gtk4::SearchEntry =
            find_typed(root).expect("the preferences window contains a search entry");
        // The window controls of the header take no focus: the first control outside the
        // search entry that does.
        let other = support::find_widget(root, &|widget| {
            widget != root
                && widget.is_focusable()
                && widget.can_focus()
                && widget != search.upcast_ref::<gtk4::Widget>()
                && !widget.is_ancestor(&search)
        })
        .expect("the preferences window contains a focusable control");

        for keyval in [gtk4::gdk::Key::k, gtk4::gdk::Key::K] {
            other.grab_focus();
            settle();
            assert!(
                !focus_is_inside(&window, &search),
                "focus starts outside the search entry before Ctrl+K ({keyval:?})"
            );

            let claiming =
                support::press_key(&window, keyval, gtk4::gdk::ModifierType::CONTROL_MASK);
            settle();

            assert_eq!(
                claiming, 1,
                "exactly one key controller must claim Ctrl+K ({keyval:?}): the search focus handler"
            );
            assert!(
                focus_is_inside(&window, &search),
                "Ctrl+K ({keyval:?}) must move focus into the search entry, got {:?}",
                RootExt::focus(&window)
            );
            assert!(
                window.is_visible(),
                "Ctrl+K ({keyval:?}) must keep the preferences window open"
            );
        }

        other.grab_focus();
        settle();
        let more = gtk4::gdk::ModifierType::CONTROL_MASK | gtk4::gdk::ModifierType::SHIFT_MASK;
        assert_eq!(
            support::press_key(&window, gtk4::gdk::Key::K, more),
            0,
            "Ctrl+Shift+K belongs to no control of the window"
        );
        assert!(!focus_is_inside(&window, &search));

        window.destroy();
    });
}

/// Return in the search entry opens the first result, also before the list is drawn, and opens
/// nothing without a result.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn return_in_the_search_entry_opens_the_first_result() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("search_return");
        let search: gtk4::SearchEntry = find_typed(window.upcast_ref())
            .expect("the preferences window contains a search entry");

        for (query, opens) in [("", false), ("qqqq", false), ("gap", true)] {
            search.grab_focus();
            settle();
            search.set_text(query);
            search.emit_by_name::<()>("activate", &[]);
            settle();
            assert_eq!(
                focus_is_inside(&window, &search),
                !opens,
                "{query:?}: the focus is on {:?}",
                RootExt::focus(&window)
            );
        }

        window.destroy();
    });
}

/// A close request (the X button, or `WindowExt::close`) hides the window
/// instead of destroying it, allowing it to be presented again later.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn close_request_hides_the_window_without_destroying_it() {
    gtk4::test_synced(|| {
        let (_app, window) = preferences_window("close_request");
        assert!(window.is_visible(), "the preferences window starts visible");

        // `window.close()` emits the `close-request` signal on `gtk4::Window`.
        window.close();
        settle();

        assert!(
            !window.is_visible(),
            "`close()` must hide the window via the `close-request` handler"
        );

        // The window must not be destroyed: presenting it again brings it back to visibility.
        window.present();
        settle();

        assert!(
            window.is_visible(),
            "the window can be re-presented after a close request"
        );

        window.destroy();
    });
}
