// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo of a setting on a real desktop (`tessera_app_test_support::undo_live`): libadwaita on
//! GNOME and plain GTK on Xfce. KDE Plasma, Windows and macOS have the same scenario in
//! `tessera-ui-qt` (`runtime`), `tessera-ui-windows` and `tessera-ui-macos` (`native_loop`).

use std::rc::Rc;
use std::sync::Mutex;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_app_test_support::harness::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_app_test_support::harness::gtk_loop::find_widget;
use tessera_app_test_support::test_env::require_profile;
use tessera_app_test_support::undo_live::{
    Desk, GapPage, TITLES, undo_moves_the_windows_back, x11_windows,
};
use tessera_backend_gnome::doubles::gnome_live::{
    Client, connect_observer, observed_frames, socket, window_titled,
};
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

/// The controls of the GTK window, plain or libadwaita.
pub(super) struct GtkPage {
    undo: String,
}

impl GtkPage {
    pub(super) fn new() -> Self {
        Self {
            undo: tessera_i18n::Localizer::with_locale("en").text("ui-toast-undo"),
        }
    }

    fn shown(&self, matches: impl Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
        gtk4::Window::list_toplevels()
            .iter()
            .find_map(|window| find_widget(window, &|widget| widget.is_mapped() && matches(widget)))
    }

    pub(super) fn slider(&self) -> Option<gtk4::Scale> {
        self.shown(|widget| widget.widget_name() == "tiling.gap-slider")
            .and_downcast()
    }

    pub(super) fn undo(&self) -> Option<gtk4::Button> {
        self.shown(|widget| {
            widget
                .downcast_ref::<gtk4::Button>()
                .is_some_and(|button| button.label().as_deref() == Some(self.undo.as_str()))
        })
        .and_downcast()
    }
}

impl GapPage for GtkPage {
    fn set_gap(&self, pixels: u32) -> bool {
        self.slider()
            .filter(WidgetExt::is_sensitive)
            .map(|slider| slider.set_value(f64::from(pixels)))
            .is_some()
    }

    fn shown_gap(&self) -> Option<u32> {
        self.slider().map(|slider| slider.value().round() as u32)
    }

    fn offers_undo(&self) -> bool {
        self.undo().is_some()
    }

    fn focus_undo(&self) -> bool {
        self.undo().is_some_and(|button| button.grab_focus())
    }

    fn press_undo(&self) -> bool {
        self.undo().map(|button| button.emit_clicked()).is_some()
    }
}

/// The critical messages of GTK, its libraries and libadwaita since `record_criticals`.
static CRITICALS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// GLib takes one log writer per process, so only one test of this program calls this.
fn record_criticals() {
    glib::log_set_writer_func(|level, fields| {
        let field = |key: &str| {
            fields
                .iter()
                .find(|field| field.key() == key)
                .and_then(|field| field.value_str())
                .unwrap_or_default()
                .to_owned()
        };
        let domain = field("GLIB_DOMAIN");
        if level == glib::LogLevel::Critical
            && matches!(
                domain.as_str(),
                "Gtk" | "Gdk" | "Gsk" | "Pango" | "GLib" | "GLib-GObject" | "Adwaita"
            )
        {
            CRITICALS
                .lock()
                .expect("the log list is not poisoned")
                .push(format!("{domain}: {}", field("MESSAGE")));
        }
        glib::log_writer_default(level, fields)
    });
}

/// The toast that offers Undo comes and goes, and the window logs no critical message.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gnome_undo_of_the_gap_moves_the_windows_back() {
    const TEST: &str = "gnome_undo_of_the_gap_moves_the_windows_back";
    if !require_profile(TEST, &["gnome-wayland"]) {
        return;
    }
    record_criticals();
    // First: the check of libadwaita otherwise starts GTK on a thread of its own.
    gtk4::init().expect("GTK display is available");
    if !libadwaita_or_unrun(TEST) {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch directory");
    let windows = TITLES.map(|title| Client::spawn(&[], dir.path(), title));
    let (mut observer, _) = connect_observer(&socket());
    let ids = TITLES.map(|title| window_titled(&mut observer, title).window.raw());
    drop(observer);

    let runtime = Rc::new(GtkRuntimeAdapter::new(adwaita_look()));
    let desk = Desk::live().expect("the GNOME session");
    let result = undo_moves_the_windows_back(runtime, &desk, GtkPage::new(), move || {
        observed_frames(&socket(), &ids)
    });
    drop(windows);
    assert_eq!(result, Ok(()));
    let criticals = CRITICALS.lock().expect("the log list is not poisoned");
    assert!(criticals.is_empty(), "{criticals:#?}");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_undo_of_the_gap_moves_the_windows_back() {
    if !require_profile("xfce_undo_of_the_gap_moves_the_windows_back", &["x11"]) {
        return;
    }
    gtk4::init().expect("GTK display is available");
    let frames = x11_windows().expect("two X11 windows");
    let runtime = Rc::new(GtkRuntimeAdapter::new(Rc::new(PlainLook)));
    let desk = Desk::live().expect("the Xfce session");
    assert_eq!(
        undo_moves_the_windows_back(runtime, &desk, GtkPage::new(), frames),
        Ok(())
    );
}
