// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract and behavior verification tests for macOS and Windows OS providers
//! in `tessera-ui` (LaunchAgents, Windows Registry Run, StatusItem, NotifyIcon, and Notifications).

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tessera_ui::toolkit::component::Level;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::hud::HudNotice;
use tessera_ui::notification::{NotificationError, NotificationStrategy, Notifier};
use tessera_ui::provider::Platform;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{
    NativeTrayBackend, NativeTrayProvider, TrayActionCallback, TrayAvailability, TrayError,
    TrayFailure, TrayIcon, TrayMenuModel, TrayProvider, UnsupportedTrayProvider,
};
use tessera_ui_test_support::adapters::{in_memory_notification, unavailable_notification};

#[test]
fn unsupported_tray_provider_for_a_named_platform_refuses_to_spawn() {
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![]);
    let localizer = Arc::new(Localizer::with_locale("en"));
    let callback: TrayActionCallback = Arc::new(|_| {});

    for platform in [Platform::MacOs, Platform::Windows] {
        let provider = UnsupportedTrayProvider::new(platform.as_str());
        assert!(matches!(
            provider.spawn(
                model.icon(),
                &tray_menu(&model),
                &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
                Arc::clone(&localizer),
                Arc::clone(&callback),
            ),
            Err(TrayError::Unsupported(name)) if name == platform.as_str()
        ));
    }
}

/// A tray host that publishes the first icon and refuses every later one: the
/// notification area went away while the session ran.
struct RefusingTrayBackend {
    published: AtomicUsize,
}

impl RefusingTrayBackend {
    fn new() -> Self {
        Self {
            published: AtomicUsize::new(0),
        }
    }

    /// The refusal the host answers with.
    fn refusal() -> TrayError {
        TrayError::ServiceUnavailable(TrayFailure::Host(
            "the notification area refused the icon".to_owned(),
        ))
    }

    /// The first icon reaches the host; the next ones do not.
    fn refuse_after_first(&self) -> Result<(), TrayError> {
        if self.published.fetch_add(1, Ordering::SeqCst) == 0 {
            Ok(())
        } else {
            Err(Self::refusal())
        }
    }
}

impl NativeTrayBackend for RefusingTrayBackend {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Available
    }

    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(&self, _: TrayIcon, _: &Tree, _: &Localizer) -> Result<(), TrayError> {
        self.refuse_after_first()
    }

    fn remove(&self) -> Result<(), TrayError> {
        Err(Self::refusal())
    }
}

/// A tray the host refuses to publish says so: the failure is reported, never
/// discarded.
#[test]
fn a_tray_the_host_refuses_to_update_reports_the_refusal() {
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]);
    let localizer = Arc::new(Localizer::with_locale("en"));
    let callback: TrayActionCallback = Arc::new(|_| {});

    let windows = NativeTrayProvider::with_backend(Arc::new(RefusingTrayBackend::new()));
    let handle = windows
        .spawn(
            model.icon(),
            &tray_menu(&model),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            Arc::clone(&localizer),
            Arc::clone(&callback),
        )
        .expect("the first icon reaches the host");
    let refusal = handle
        .update(
            model.icon(),
            &tray_menu(&model),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .expect_err("the refused update is reported");
    assert!(
        matches!(refusal, TrayError::ServiceUnavailable(_)),
        "{refusal:?}"
    );
    assert_eq!(
        refusal.message_id(),
        tessera_i18n::ids::ERROR_TRAY_SERVICE_UNAVAILABLE
    );
    // The id is a catalog id: the reader gets prose, never the key.
    let en = refusal.text(&Localizer::with_locale("en"));
    let pt = refusal.text(&Localizer::with_locale("pt-BR"));
    assert!(!en.contains("error-tray-service-unavailable"), "{en}");
    assert!(!pt.contains("error-tray-service-unavailable"), "{pt}");
    assert_ne!(en, pt, "the refusal reads in the reader's language");

    // The relocalization and the removal refuse as well, and are reported.
    assert!(
        handle
            .set_localizer(Arc::new(Localizer::with_locale("pt-BR")))
            .is_err(),
        "the refused relocalization is reported"
    );
    assert!(
        handle.shutdown().is_err(),
        "the refused removal is reported"
    );

    // The macOS status item refuses the same way.
    let macos = NativeTrayProvider::with_backend(Arc::new(RefusingTrayBackend::new()));
    let handle = macos
        .spawn(
            model.icon(),
            &tray_menu(&model),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            Arc::clone(&localizer),
            callback,
        )
        .expect("the first status item reaches the host");
    assert!(matches!(
        handle.update(
            model.icon(),
            &tray_menu(&model),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        ),
        Err(TrayError::ServiceUnavailable(_))
    ));
}

#[test]
fn failed_notification_delivery_reports_the_typed_error() {
    let (provider, backend) = in_memory_notification();
    assert!(provider.availability().is_available());

    assert_eq!(
        provider.try_deliver(
            "Tessera",
            &HudNotice::told(Level::Info, String::from("Layout: Tall"))
        ),
        Ok(())
    );
    assert_eq!(
        backend.delivered(),
        vec![("Tessera".to_owned(), "Layout: Tall".to_owned())]
    );

    // Graceful fallback when unavailable (e.g. notification center permission denied).
    let unavailable_provider = unavailable_notification(NotificationError::DeliveryFailed(
        "permission denied by notification center".to_owned(),
    ));
    assert!(unavailable_provider.availability().is_unavailable());

    let err = unavailable_provider
        .try_deliver(
            "Tessera",
            &HudNotice::told(Level::Info, String::from("Layout: Wide")),
        )
        .expect_err("must report DeliveryFailed");
    assert!(matches!(err, NotificationError::DeliveryFailed(_)));
}

#[test]
fn notifier_delivers_through_the_system_provider_and_falls_back_to_the_hud() {
    let (system_strategy, system_backend) = in_memory_notification();

    struct StubHud(Arc<Mutex<Vec<String>>>);
    impl NotificationStrategy for StubHud {
        fn try_deliver(&self, title: &str, content: &HudNotice) -> Result<(), NotificationError> {
            self.0
                .lock()
                .unwrap()
                .push(format!("{title}: {}", content.text));
            Ok(())
        }
    }

    let hud_log = Arc::new(Mutex::new(Vec::new()));

    // With macOS provider.
    let system_notifier = Notifier::with_strategies(
        NotificationStyle::System,
        std::rc::Rc::new(system_strategy),
        std::rc::Rc::new(StubHud(Arc::clone(&hud_log))),
    );
    system_notifier.notify(
        Level::Info,
        "Tessera",
        "System Alert",
        &Localizer::with_locale("en"),
    );
    assert_eq!(
        system_backend.delivered(),
        vec![("Tessera".to_owned(), "System Alert".to_owned())]
    );
    assert!(
        hud_log.lock().unwrap().is_empty(),
        "HUD not duplicated on success"
    );

    // When OS provider fails, Notifier falls back to HUD.
    let failing_system =
        unavailable_notification(NotificationError::DeliveryFailed("denied".to_owned()));
    let fallback_notifier = Notifier::with_strategies(
        NotificationStyle::System,
        std::rc::Rc::new(failing_system),
        std::rc::Rc::new(StubHud(Arc::clone(&hud_log))),
    );
    fallback_notifier.notify(
        Level::Info,
        "Tessera",
        "Fallback alert",
        &Localizer::with_locale("en"),
    );
    assert_eq!(
        *hud_log.lock().unwrap(),
        vec!["Tessera: Fallback alert".to_owned()]
    );
}
