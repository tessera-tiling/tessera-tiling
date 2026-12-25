// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::Cell;

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::{DrawnValues, NoticeValues};
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::toolkit::tray::notification_of;

use super::{
    NativeNotificationBackend, NotificationError, SystemNotificationBackend, supports_body_markup,
};

/// What the backend builds for the card of `title` and `body`.
fn built(
    backend: &SystemNotificationBackend,
    title: &str,
    body: &str,
    body_markup: Option<bool>,
) -> notify_rust::Notification {
    let localizer = Localizer::with_locale("en");
    backend
        .notification(
            &notification_of(
                title,
                tessera_ui::hud::HudNotice::told(tessera_ui::toolkit::component::Level::Info, body),
            ),
            &localizer,
            body_markup,
        )
        .expect("a notification card builds a notification")
}

#[test]
fn a_system_notification_escapes_markup_in_its_body_only() {
    let notification = built(
        &SystemNotificationBackend::default(),
        "<b>&x",
        "<b>&x",
        Some(true),
    );

    assert_eq!(notification.body, "&lt;b&gt;&amp;x");
    assert_eq!(
        notification.summary, "<b>&x",
        "the specification reads the summary as plain text"
    );
}

#[test]
fn a_server_without_body_markup_gets_the_body_as_written() {
    let notification = built(
        &SystemNotificationBackend::default(),
        "Tessera",
        "<b>&x",
        Some(false),
    );

    assert_eq!(notification.body, "<b>&x");
}

#[test]
fn the_card_names_the_application_and_picks_its_icon_from_the_tree() {
    let notification = built(
        &SystemNotificationBackend::default(),
        "Tessera",
        "x",
        Some(false),
    );

    assert_eq!(notification.appname, "Tessera");
    assert_eq!(notification.summary, "Tessera");
    assert_eq!(notification.icon, tessera_ui::APPLICATION_ID);
}

#[test]
fn a_tree_that_is_no_notification_card_builds_nothing() {
    let localizer = Localizer::with_locale("en");
    let tray = tessera_ui::toolkit::tray::tray_menu(&tessera_ui::tray::TrayMenuModel::new(
        true,
        tessera_core::layout::LayoutId::Grid,
        vec![tessera_core::layout::LayoutId::Grid],
    ));

    assert!(
        SystemNotificationBackend::default()
            .notification(&tray, &localizer, None)
            .is_none()
    );
}

#[test]
fn the_display_time_is_the_drawn_value_the_realization_hands_the_peer() {
    let mut backend = SystemNotificationBackend::default();
    let default = built(&backend, "Tessera", "x", None).timeout;
    assert_eq!(
        default,
        notify_rust::Timeout::Milliseconds(DrawnValues::DEFAULT.notice.timeout_ms)
    );

    let tree: Tree = notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(tessera_ui::toolkit::component::Level::Info, "x"),
    );
    let drawn = DrawnValues {
        notice: NoticeValues {
            timeout_ms: 7000,
            ..DrawnValues::DEFAULT.notice
        },
        ..DrawnValues::DEFAULT
    };
    let node = ResolvedNode::of(
        tree.root(),
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }),
        &Localizer::with_locale("en"),
        Rc::new(drawn),
    );
    backend.update(&node);

    assert_eq!(
        built(&backend, "Tessera", "x", None).timeout,
        notify_rust::Timeout::Milliseconds(7000)
    );
}

#[test]
fn body_markup_is_read_from_the_server_capabilities() {
    let capabilities = |names: &[&str]| {
        names
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>()
    };

    assert!(supports_body_markup(&capabilities(&[
        "actions",
        "body",
        "body-markup"
    ])));
    assert!(!supports_body_markup(&capabilities(&["actions", "body"])));
}

#[test]
fn a_notification_inside_the_failure_window_reaches_the_hud_without_the_bus() {
    use std::rc::Rc;
    use std::sync::Arc;

    use tessera_ui::NotificationStrategy;
    use tessera_ui::hud::HudNotice;
    use tessera_ui::notification::{NativeNotificationProvider, Notifier};

    struct CountingHud(Rc<Cell<usize>>);
    impl NotificationStrategy for CountingHud {
        fn try_deliver(&self, _: &str, _: &HudNotice) -> Result<(), NotificationError> {
            self.0.set(self.0.get() + 1);
            Ok(())
        }
    }

    let system = SystemNotificationBackend::default();
    system.close_bus();
    let hud_calls = Rc::new(Cell::new(0));
    let notifier = Notifier::with_strategies(
        tessera_settings::NotificationStyle::System,
        Rc::new(NativeNotificationProvider::with_backend(Arc::new(system))),
        Rc::new(CountingHud(hud_calls.clone())),
    );

    // The breaker's own message: a real D-Bus error is also `DeliveryFailed`.
    assert!(matches!(
        notifier.try_notify(
            tessera_ui::toolkit::component::Level::Info,
            "Tessera",
            "Layout: Wide",
            &tessera_i18n::Localizer::with_locale("en")
        ),
        Ok(Some(NotificationError::ServerSilent))
    ));
    assert_eq!(hud_calls.get(), 1, "the HUD shows the message");
}

#[test]
fn post_fails_inside_the_failure_window_without_the_bus() {
    let backend = SystemNotificationBackend::default();
    backend.close_bus();

    assert!(matches!(
        backend.post(
            &notification_of(
                "Tessera",
                tessera_ui::hud::HudNotice::told(
                    tessera_ui::toolkit::component::Level::Info,
                    "Layout: Wide"
                )
            ),
            &Localizer::with_locale("en"),
            std::sync::Arc::new(|_| {})
        ),
        Err(NotificationError::ServerSilent)
    ));
}

#[test]
fn a_server_that_cannot_be_asked_is_taken_to_parse_markup_and_is_asked_again() {
    let backend = SystemNotificationBackend::default();
    let asked = Cell::new(0);
    let unreachable = || {
        asked.set(asked.get() + 1);
        None
    };

    assert_eq!(backend.body_markup_with(unreachable), None);
    assert_eq!(backend.body_markup_with(unreachable), None);
    assert_eq!(asked.get(), 2, "an unanswered ask is not remembered");
}

#[test]
fn the_server_answer_is_remembered_after_the_first_ask() {
    let backend = SystemNotificationBackend::default();
    let asked = Cell::new(0);

    assert_eq!(
        backend.body_markup_with(|| {
            asked.set(asked.get() + 1);
            Some(false)
        }),
        Some(false)
    );
    assert_eq!(
        backend.body_markup_with(|| {
            asked.set(asked.get() + 1);
            Some(true)
        }),
        Some(false),
        "the first answer stands"
    );
    assert_eq!(asked.get(), 1, "the server is asked once");
}

mod factory {
    use tessera_ui::NotificationError;
    use tessera_ui::toolkit::drawn::DrawnValues;

    use super::super::spawn_notifier;

    /// The factory hands over the session bus's provider: with no notification service on the
    /// bus it refuses with the typed, localized `DeliveryFailed`. Needs the `dbus` live session,
    /// so it is a Tier 4 test.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_factory_notifier_refuses_typed_where_the_bus_has_no_service() {
        if !tessera_ui_test_support::test_support::test_env::require_profile(
            "notifier_factory",
            &["dbus"],
        ) {
            return;
        }
        assert!(matches!(
            tessera_ui_test_support::conformance::notification_refuses(&*spawn_notifier(
                &DrawnValues::DEFAULT,
                std::sync::Arc::new(|_| {})
            )),
            NotificationError::DeliveryFailed(_)
        ));
    }
}
