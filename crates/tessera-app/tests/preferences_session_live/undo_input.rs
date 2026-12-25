// SPDX-License-Identifier: GPL-3.0-or-later
//! Separate live processes for pointer hold and keyboard history on GNOME and Xfce.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_app_test_support::harness::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_app_test_support::test_env::require_profile;
use tessera_app_test_support::undo_input::{Check, InputPage, check_input};
use tessera_app_test_support::undo_live::{Desk, TITLES, x11_windows};
use tessera_backend_gnome::doubles::gnome_live::{
    Client, connect_observer, observed_frames, socket, window_titled,
};
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_linux_test_support::gtk::{hittable_centre, hover_widget, press_keys};

use super::undo_live::GtkPage;

impl InputPage for GtkPage {
    type Pointer = Option<Pointer>;

    fn move_to_undo(&self, pointer: &mut Option<Pointer>, origin: Option<(i32, i32)>) -> bool {
        let Some(button) = self.undo() else {
            return false;
        };
        let Some(window) = button.root().and_downcast::<gtk4::Window>() else {
            return false;
        };
        let Some((x, y)) = hittable_centre(&window, button.upcast_ref()) else {
            return false;
        };
        if let Some(mutter) = pointer {
            let Some((left, top)) = origin else {
                return false;
            };
            mutter.move_to(left + x.round() as i32, top + y.round() as i32);
        } else {
            hover_widget(&window, &button);
        }
        true
    }

    fn hovering_without_focus(&self) -> bool {
        self.undo().is_some_and(|button| {
            !button.is_focus() && button.state_flags().contains(gtk4::StateFlags::PRELIGHT)
        })
    }

    fn undo_key(&self) {
        let window = self
            .slider()
            .and_then(|slider| slider.root())
            .and_downcast::<gtk4::Window>()
            .expect("the gap window");
        press_keys(&window, &["ctrl+z"]);
    }
}

fn gnome(test: &str, hover: bool) {
    if !require_profile(test, &["gnome-wayland"]) {
        return;
    }
    gtk4::init().expect("GTK display");
    if !libadwaita_or_unrun(test) {
        return;
    }
    let dir = tempfile::tempdir().expect("private clients");
    let windows = TITLES.map(|title| Client::spawn(&[], dir.path(), title));
    let (mut observer, _) = connect_observer(&socket());
    let ids = TITLES.map(|title| window_titled(&mut observer, title).window.raw());
    drop(observer);
    let check = if hover {
        Check::Hover(Some(Pointer::start(dir.path())))
    } else {
        Check::Keys
    };
    let runtime = Rc::new(GtkRuntimeAdapter::new(adwaita_look()));
    let desk = Desk::live().expect("GNOME session");
    let result = check_input(runtime, &desk, GtkPage::new(), check, move || {
        observed_frames(&socket(), &ids)
    });
    drop(windows);
    assert_eq!(result, Ok(()));
}

fn xfce(test: &str, check: Check<Option<Pointer>>) {
    if !require_profile(test, &["x11"]) {
        return;
    }
    gtk4::init().expect("GTK display");
    let frames = x11_windows().expect("two X11 windows");
    let runtime = Rc::new(GtkRuntimeAdapter::new(Rc::new(PlainLook)));
    let desk = Desk::live().expect("Xfce session");
    assert_eq!(
        check_input(runtime, &desk, GtkPage::new(), check, frames),
        Ok(())
    );
}

#[test]
#[ignore = "live GNOME Wayland session"]
fn gnome_pointer_holds_undo() {
    gnome("gnome_pointer_holds_undo", true);
}

#[test]
#[ignore = "live GNOME Wayland session"]
fn gnome_two_undo_keys() {
    gnome("gnome_two_undo_keys", false);
}

#[test]
#[ignore = "live Xfce session"]
fn xfce_pointer_holds_undo() {
    xfce("xfce_pointer_holds_undo", Check::Hover(None));
}

#[test]
#[ignore = "live Xfce session"]
fn xfce_two_undo_keys() {
    xfce("xfce_two_undo_keys", Check::Keys);
}
