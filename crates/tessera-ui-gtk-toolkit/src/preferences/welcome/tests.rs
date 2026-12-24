// SPDX-License-Identifier: GPL-3.0-or-later
//! Native activation completes on a later turn of the GTK main loop.

use super::*;
use crate::preferences::{
    PlainLook,
    test_support::{pump_until, test_application},
    widgets::common::find_where,
};
use std::{
    cell::Cell,
    time::{Duration, Instant},
};
use tessera_ui::preferences::{PreferencesModel, Welcome};

#[test]
#[ignore = "live session: needs GTK on a display"]
fn welcome_press_survives_an_unchanged_refresh() {
    gtk4::test_synced(|| press_during_refresh(false));
}

#[test]
#[ignore = "live session: needs GTK on a display"]
fn welcome_press_survives_a_login_change() {
    gtk4::test_synced(|| press_during_refresh(true));
}

fn press_during_refresh(change_login: bool) {
    let app = test_application();
    let host = Rc::new(Host::new(&app));
    let look: Rc<dyn GtkLook> = Rc::new(PlainLook);
    let model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &tessera_i18n::Localizer::with_locale("en"),
    );
    let login = Rc::new(Cell::new(false));
    let snapshot = login.clone();
    let answers = Rc::new(RefCell::new(Vec::new()));
    let sink = answers.clone();
    let services = PreferencesServices::new(
        Rc::new(move || {
            let mut current = model.clone();
            current.welcome = Some(Welcome {
                can_arrange: false,
                start_at_login: Some(snapshot.get()),
                needs_permission: false,
            });
            current
        }),
        Rc::new(move |change| {
            if !matches!(change, C::WelcomeShown) {
                sink.borrow_mut().push(change);
            }
            Ok(())
        }),
    );
    assert!(host.show(&services, &look, true));
    let window = app.windows().pop().expect("Welcome opened");
    pump_until("Welcome mapped", || window.is_mapped());
    // With Arrange unavailable the core gives Not now the default.
    let later = window.default_widget().expect("Not now");
    let check = find_where(window.upcast_ref(), &|w| w.is::<gtk4::CheckButton>())
        .and_downcast::<gtk4::CheckButton>()
        .expect("login box");
    assert!(!check.is_active());
    let activated = Rc::new(Cell::new(None));
    let seen = activated.clone();
    later
        .downcast_ref::<gtk4::Button>()
        .expect("Not now button")
        .connect_activate(move |_| seen.set(Some(Instant::now())));
    tessera_ui_linux_test_support::gtk::press_keys(&window, &["Return"]);
    pump_until("Return activates Not now", || activated.get().is_some());
    assert!(answers.borrow().is_empty());
    login.set(change_login);
    assert!(activated.get().unwrap().elapsed() < Duration::from_millis(250));
    assert!(host.show(&services, &look, false));
    let start = Instant::now();
    pump_until("GTK activation timeout", || {
        start.elapsed() >= Duration::from_millis(500)
    });
    assert_eq!(&*answers.borrow(), &[C::PressWelcome(P::NotNow)]);
    assert_eq!(window.default_widget().as_ref(), Some(&later));
    assert!(check.is_ancestor(&window));
    assert_eq!(check.is_active(), change_login);
    window.destroy();
}
