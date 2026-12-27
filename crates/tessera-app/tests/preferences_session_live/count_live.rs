// SPDX-License-Identifier: GPL-3.0-or-later
//! The number of main windows (`tessera_app_test_support::count_live`) under the pointer of a
//! real desktop: libadwaita on GNOME and plain GTK on Xfce. Both draw minus, a box with the number
//! and plus.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_app_test_support::count_live::{CountPage, End, count_moves_the_windows};
use tessera_app_test_support::harness::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_app_test_support::harness::gtk_loop::find_widget;
use tessera_app_test_support::test_env::require_profile;
use tessera_app_test_support::undo_live::{Desk, TITLES, x11_windows};
use tessera_backend_gnome::doubles::gnome_live::{
    Client, connect_observer, observed_frames, socket, window_titled,
};
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_linux_test_support::gtk::{KeyboardInput, click_widget, hittable_centre};

/// The GTK window, with the pointer of Mutter where the session is Wayland.
struct GtkCount(Option<Pointer>);

impl GtkCount {
    /// The box that shows the number and takes a typed one.
    fn field(&self) -> Option<gtk4::Entry> {
        gtk4::Window::list_toplevels()
            .iter()
            .find_map(|window| {
                find_widget(window, &|widget| {
                    widget.widget_name() == "session.main-pane-count" && widget.is::<gtk4::Entry>()
                })
            })
            .and_downcast()
    }
}

impl CountPage for GtkCount {
    fn shown_count(&self) -> Option<u32> {
        let field = self.field().filter(gtk4::Entry::is_mapped)?;
        field.text().parse().ok()
    }

    fn press(&mut self, more: bool, origin: Option<(i32, i32)>) -> bool {
        let label = if more { "+" } else { "\u{2212}" };
        let Some(button) = self
            .field()
            .and_then(|field| field.parent())
            .and_then(|row| {
                find_widget(&row, &|widget| {
                    widget
                        .downcast_ref::<gtk4::Button>()
                        .is_some_and(|button| button.label().as_deref() == Some(label))
                })
            })
        else {
            return false;
        };
        let Some(window) = button.root().and_downcast::<gtk4::Window>() else {
            return false;
        };
        let Some((x, y)) = hittable_centre(&window, &button) else {
            // The page scrolls to the control that takes the focus.
            button.grab_focus();
            return false;
        };
        let Some(pointer) = &mut self.0 else {
            click_widget(&window, &button);
            return true;
        };
        let Some((left, top)) = origin else {
            return false;
        };
        let (x, y) = (left + x.round() as i32, top + y.round() as i32);
        pointer.press_at(x, y);
        pointer.release_at(x, y);
        true
    }

    fn has_box(&self) -> bool {
        self.field().is_some_and(|field| field.is_mapped())
    }

    fn type_in(&mut self, count: u32, end: End, _: Option<(i32, i32)>) -> bool {
        let Some(field) = self.field() else {
            return false;
        };
        let Some(window) = field.root().and_downcast::<gtk4::Window>() else {
            return false;
        };
        // The focus selects the number in the box, so the keys replace it.
        field.grab_focus();
        // The pointer fixture tracks relative moves. The keyboard must leave it where it was.
        let input = KeyboardInput::keeping_pointer(&window);
        input.press(&count.to_string());
        match end {
            End::Return => input.press("Return"),
            End::Leave => input.press("Tab"),
            End::Open => {}
        }
        true
    }
}

#[test]
#[ignore = "live GNOME Wayland session"]
fn gnome_count_moves_the_windows() {
    const TEST: &str = "gnome_count_moves_the_windows";
    if !require_profile(TEST, &["gnome-wayland"]) {
        return;
    }
    gtk4::init().expect("GTK display");
    if !libadwaita_or_unrun(TEST) {
        return;
    }
    let dir = tempfile::tempdir().expect("private clients");
    let windows = TITLES.map(|title| Client::spawn(&[], dir.path(), title));
    let (mut observer, _) = connect_observer(&socket());
    let ids = TITLES.map(|title| window_titled(&mut observer, title).window.raw());
    drop(observer);
    let page = GtkCount(Some(Pointer::start(dir.path())));
    let runtime = Rc::new(GtkRuntimeAdapter::new(adwaita_look()));
    let desk = Desk::live().expect("GNOME session");
    let result = count_moves_the_windows("GNOME (libadwaita)", runtime, &desk, page, move || {
        observed_frames(&socket(), &ids)
    });
    drop(windows);
    assert_eq!(result, Ok(()));
}

#[test]
#[ignore = "live Xfce session"]
fn xfce_count_moves_the_windows() {
    if !require_profile("xfce_count_moves_the_windows", &["x11"]) {
        return;
    }
    gtk4::init().expect("GTK display");
    let frames = x11_windows().expect("two X11 windows");
    let runtime = Rc::new(GtkRuntimeAdapter::new(Rc::new(PlainLook)));
    let desk = Desk::live().expect("Xfce session");
    assert_eq!(
        count_moves_the_windows("Xfce (GTK)", runtime, &desk, GtkCount(None), frames),
        Ok(())
    );
}
