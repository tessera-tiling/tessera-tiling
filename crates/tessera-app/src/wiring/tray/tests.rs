// SPDX-License-Identifier: GPL-3.0-or-later
mod provider;

use super::*;

use crate::wiring::session_helpers::session_with_config;

#[test]
fn the_tray_offers_the_profiles_where_they_are_offered_and_locks_them_without_pro() {
    use tessera_ui::tray::TrayProfiles;

    let (_dir, mut session) = session_with_config(
        "profiles:\n  - name: docked\n    priority: 10\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margins: false\n  - name: broken\n    priority: 500\n",
    );
    session.with_feature_access(crate::extensions::uniform_state(
        tessera_ui::extension::FeatureGate::Available,
    ));
    assert_eq!(
        tray_model(&session).profiles,
        Some(TrayProfiles {
            names: vec!["docked".to_owned()],
            manual: None,
            locked: false,
        })
    );
    session.with_feature_access(crate::extensions::uniform_state(
        tessera_ui::extension::FeatureGate::Locked,
    ));
    assert_eq!(
        tray_model(&session)
            .profiles
            .map(|profiles| profiles.locked),
        Some(true)
    );
    session.with_feature_access(crate::extensions::uniform_state(
        tessera_ui::extension::FeatureGate::Unsupported,
    ));
    assert_eq!(tray_model(&session).profiles, None);
}

#[test]
fn a_failed_spawn_hides_the_icon_switch_until_a_spawn_succeeds() {
    use tessera_ui::tray::{NoopTrayHandle, TrayAvailability, TrayError, TrayFailure};

    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let slot = Rc::new(RefCell::new(None));
    let active_locale = Rc::new(std::cell::Cell::new("en"));
    let succeeds = Rc::new(std::cell::Cell::new(false));
    let mut reconcile = tray_visibility_with(&session, &slot, &active_locale, Arc::new(|_| {}), {
        let succeeds = Rc::clone(&succeeds);
        move |session, _, _| {
            let result = if succeeds.get() {
                Ok(Box::new(NoopTrayHandle) as Box<dyn tessera_ui::tray::TrayHandle>)
            } else {
                Err(TrayError::ServiceUnavailable(TrayFailure::Host(
                    "no tray host".to_owned(),
                )))
            };
            finish_tray_spawn(session, "en", result)
        }
    });
    let set_hidden = |hidden: bool| {
        session
            .borrow_mut()
            .store
            .update_prefs(|p| p.hide_menu_bar_icon = hidden)
            .unwrap();
    };

    set_hidden(true);
    reconcile();
    set_hidden(false);
    reconcile();
    assert!(slot.borrow().is_none());
    assert!(session.borrow().tray_availability.is_unavailable());
    assert!(
        !preferences_model(&session.borrow())
            .general
            .control_offered("application.show-tray-icon")
    );

    succeeds.set(true);
    set_hidden(true);
    reconcile();
    set_hidden(false);
    reconcile();
    assert!(slot.borrow().is_some());
    assert_eq!(
        session.borrow().tray_availability,
        TrayAvailability::Available
    );
    assert!(
        preferences_model(&session.borrow())
            .general
            .control_offered("application.show-tray-icon")
    );
    set_hidden(true);
    reconcile();
    assert!(session.borrow().tray_availability.is_available());
    assert!(
        preferences_model(&session.borrow())
            .general
            .control_offered("application.show-tray-icon")
    );
}

/// A spawn that failed is retried when the icon turns visible again, not on
/// every poll tick.
#[test]
fn a_failed_tray_spawn_is_retried_per_visibility_change_not_per_tick() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let slot = Rc::new(RefCell::new(None));
    let active_locale = Rc::new(std::cell::Cell::new("en"));
    let spawns = Rc::new(std::cell::Cell::new(0_u32));
    let mut reconcile = tray_visibility_with(&session, &slot, &active_locale, Arc::new(|_| {}), {
        let spawns = Rc::clone(&spawns);
        move |_, _, _| {
            spawns.set(spawns.get() + 1);
            None
        }
    });
    let set_hidden = |hidden: bool| {
        session
            .borrow_mut()
            .store
            .update_prefs(|p| p.hide_menu_bar_icon = hidden)
            .unwrap();
    };

    for _ in 0..5 {
        reconcile();
    }
    assert_eq!(
        spawns.get(),
        0,
        "startup owns the first attempt; ticks do not retry"
    );

    set_hidden(true);
    reconcile();
    set_hidden(false);
    for _ in 0..5 {
        reconcile();
    }
    assert_eq!(spawns.get(), 1, "one retry for the hidden → visible change");
}
