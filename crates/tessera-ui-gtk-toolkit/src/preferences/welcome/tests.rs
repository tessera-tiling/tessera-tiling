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
use tessera_ui::preferences::{PreferencesModel, Welcome, WelcomePress as P};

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
    // What Return does while it is held down. Its release would end the press before the refresh.
    assert!(later.activate());
    assert!(answers.borrow().is_empty());
    login.set(change_login);
    assert!(host.show(&services, &look, false));
    assert!(answers.borrow().is_empty());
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
