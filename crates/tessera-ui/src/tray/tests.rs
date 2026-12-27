// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for the tray provider contract.

use tessera_core::layout::LayoutId;

use super::*;

#[test]
fn test_unsupported_tray_provider() {
    let provider = UnsupportedTrayProvider::new("macos");
    let cycle = vec![LayoutId::Tall];
    let model = TrayMenuModel::new(false, LayoutId::Tall, cycle);
    let localizer = Arc::new(Localizer::with_locale("en"));
    let callback: TrayActionCallback = Arc::new(|_| {});

    let err = match provider.spawn(
        model.icon(),
        &crate::toolkit::tray::tray_menu(&model),
        &crate::toolkit::drawn::DrawnValues::DEFAULT,
        localizer,
        callback,
    ) {
        Err(err) => err,
        Ok(_) => panic!("should fail on unsupported"),
    };
    assert_eq!(err, TrayError::Unsupported("macos"));
    assert_eq!(
        err.text(&Localizer::with_locale("en")),
        "tray is not supported on platform: macos"
    );
}

#[test]
fn test_tray_error_formatting() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    let unsupported = TrayError::Unsupported("windows");
    assert_eq!(
        unsupported.text(&english),
        english.text_with_pairs(
            unsupported.message_id().as_str(),
            &[("platform", "windows".to_owned())]
        )
    );
    assert_eq!(
        unsupported.text(&portuguese),
        portuguese.text_with_pairs(
            unsupported.message_id().as_str(),
            &[("platform", "windows".to_owned())]
        )
    );

    let unavailable = TrayError::ServiceUnavailable(TrayFailure::Host("no watcher".to_owned()));
    assert_eq!(
        unavailable.text(&english),
        english.text_with_pairs(
            unavailable.message_id().as_str(),
            &[("reason", "no watcher".to_owned())]
        )
    );
    assert_eq!(
        unavailable.text(&portuguese),
        portuguese.text_with_pairs(
            unavailable.message_id().as_str(),
            &[("reason", "no watcher".to_owned())]
        )
    );

    let spawn_failed = TrayError::SpawnFailed(TrayFailure::Host("connection reset".to_owned()));
    assert_eq!(
        spawn_failed.text(&english),
        english.text_with_pairs(
            spawn_failed.message_id().as_str(),
            &[("reason", "connection reset".to_owned())]
        )
    );
    assert_eq!(
        spawn_failed.text(&portuguese),
        portuguese.text_with_pairs(
            spawn_failed.message_id().as_str(),
            &[("reason", "connection reset".to_owned())]
        )
    );
}

#[test]
fn the_permission_pause_replaces_the_state_line_wherever_it_is() {
    let localizer = Localizer::with_locale("en");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall])
        .with_permission_missing(true);
    let items =
        crate::toolkit::tray::tray_items(&crate::toolkit::tray::tray_menu(&model), &localizer);
    let reason = localizer.text("ui-tray-state-permission");
    let state = items
        .iter()
        .find(|item| item.action.is_none() && !item.is_separator && item.submenu.is_empty())
        .expect("a state line");
    assert_eq!(state.label, reason);
    assert!(!state.enabled);
    assert_eq!(items.iter().filter(|item| item.label == reason).count(), 1);
}

#[test]
fn a_stopped_service_is_worded_in_the_localizers_language() {
    let stopped = TrayError::ServiceUnavailable(TrayFailure::ServiceStopped);

    let english = stopped.text(&Localizer::with_locale("en"));
    let portuguese = stopped.text(&Localizer::with_locale("pt-BR"));

    assert_eq!(
        english,
        "tray service unavailable: the StatusNotifierItem service stopped"
    );
    assert_ne!(english, portuguese);
    assert!(!portuguese.contains("error-ui-freedesktop-tray-stopped"));
}

#[test]
fn unavailable_and_failed_offered_trays_decline_for_fallback() {
    let called = std::cell::Cell::new(false);
    let absent = spawn_when_available(false, "panel", || {
        called.set(true);
        Ok::<_, ()>(1)
    });
    assert_eq!(absent, Err(TrayError::Unsupported("panel")));
    assert!(!called.get());
    assert_eq!(
        spawn_when_available(true, "panel", || Err::<u8, _>(())),
        Err(TrayError::Unsupported("panel"))
    );
    assert_eq!(
        spawn_when_available(true, "panel", || Ok::<_, ()>(7)),
        Ok(7)
    );
}
