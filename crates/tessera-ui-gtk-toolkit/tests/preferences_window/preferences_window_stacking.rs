// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::test_env;

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

/// The `u32` items of the root-or-window property `name`.
fn property(window: Option<u32>, name: &[u8]) -> Vec<u32> {
    let (connection, screen) =
        x11rb::connect(None).expect("the private X server accepts a connection");
    let atom = connection
        .intern_atom(false, name)
        .expect("the request is sent")
        .reply()
        .expect("the server answers")
        .atom;
    let target = window.unwrap_or(connection.setup().roots[screen].root);
    connection
        .get_property(false, target, atom, AtomEnum::ANY, 0, 1024)
        .expect("the request is sent")
        .reply()
        .expect("the server answers")
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default()
}

fn atom_of(name: &[u8]) -> u32 {
    let (connection, _) = x11rb::connect(None).expect("the private X server accepts a connection");
    connection
        .intern_atom(false, name)
        .expect("the request is sent")
        .reply()
        .expect("the server answers")
        .atom
}

fn xid(window: &gtk4::Window) -> u32 {
    window
        .surface()
        .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
        .expect("the window sits on an X11 surface")
        .xid() as u32
}

/// Maps `window` and waits until it has an X window the manager has managed.
fn map(window: &gtk4::Window) -> u32 {
    window.present();
    assert!(
        support::wait_until(|| window.is_mapped() && window.surface().is_some()),
        "the window is mapped"
    );
    support::settle_for(60, Duration::from_millis(10));
    let id = xid(window);
    assert!(
        support::wait_until(|| property(None, b"_NET_CLIENT_LIST").contains(&id)),
        "the window manager manages the window"
    );
    id
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_window_is_not_kept_above_and_a_later_window_covers_it() {
    if !test_env::require_profile("preferences_window_stacking", &["x11", "all"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.preferences_stacking");
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let preferences = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        let preferences_id = map(preferences.upcast_ref());

        let other = gtk4::Window::new();
        let other_id = map(&other);

        let state = property(Some(preferences_id), b"_NET_WM_STATE");
        assert!(
            !state.contains(&atom_of(b"_NET_WM_STATE_ABOVE")),
            "the preferences window is kept above the others: {state:?}"
        );
        assert!(
            support::wait_until(|| property(None, b"_NET_CLIENT_LIST_STACKING").contains(&other_id)),
            "the window manager publishes the stacking order"
        );
        let stack = property(None, b"_NET_CLIENT_LIST_STACKING");
        let position = |id| stack.iter().position(|&client| client == id);
        assert!(
            position(other_id) > position(preferences_id),
            "a window mapped after Preferences is not stacked above it: {stack:?}"
        );
        other.destroy();
        preferences.destroy();
    })
}
