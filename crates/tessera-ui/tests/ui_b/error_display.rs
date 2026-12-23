// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Display` of every typed failure of this crate is its catalog id and its data, with no
//! translation: a log line carries the same technical text in every language, and the words a
//! reader sees come from `text(&Localizer)` where the failure is shown.

use tessera_i18n::Localizer;

use tessera_i18n::UI_PLUGIN_ENTRY_NO_HEADER;
use tessera_ui::tray::TrayFailure;
use tessera_ui::{
    AutostartError, IntegrationError, IntegrationFault, LocationFault, NotificationError,
    OpenError, TrayError, UiProviderId, UiRuntimeError, UiRuntimeFailure, UiUnavailableReason,
};

#[test]
fn a_notification_error_displays_its_id_and_its_reason() {
    let payload_free = [
        NotificationError::UnsupportedPlatform,
        NotificationError::HudUnavailable,
        NotificationError::PermissionDenied,
        NotificationError::PermissionPending,
        NotificationError::NoAppBundle,
        NotificationError::ServerSilent,
    ];
    for error in payload_free {
        assert_eq!(error.to_string(), error.message_id().as_str());
    }

    let delivery = NotificationError::DeliveryFailed("no session bus".to_owned());
    assert_eq!(
        delivery.to_string(),
        "error-notification-delivery-failed: no session bus"
    );
}

#[test]
fn an_autostart_error_displays_its_id_and_its_detail() {
    assert_eq!(
        AutostartError::ApprovalRequired.to_string(),
        "error-app-autostart-requires-approval",
        "a failure without a detail is the id alone"
    );
    let with_detail = [
        (
            AutostartError::Unsupported("plan9"),
            "error-app-platform-unsupported: plan9",
        ),
        (
            AutostartError::PermissionDenied("denied".to_owned()),
            "error-app-operation-permission-required: denied",
        ),
        (
            AutostartError::VerificationFailed("foreign entry".to_owned()),
            "error-app-operation-incomplete-observation: foreign entry",
        ),
        (
            AutostartError::IoFailure("disk full".to_owned()),
            "error-app-operation-request-failed: disk full",
        ),
    ];
    for (error, expected) in with_detail {
        assert_eq!(error.to_string(), expected);
        assert!(error.to_string().starts_with(error.message_id().as_str()));
    }
}

#[test]
fn a_tray_error_displays_its_id_and_the_cause() {
    let failures = [
        (
            TrayError::Unsupported("plan9"),
            "error-tray-unsupported: plan9",
        ),
        (
            TrayError::ServiceUnavailable(TrayFailure::Host("no host".to_owned())),
            "error-tray-service-unavailable: no host",
        ),
        (
            TrayError::SpawnFailed(TrayFailure::ServiceStopped),
            "error-tray-spawn-failed: error-ui-freedesktop-tray-stopped",
        ),
    ];
    for (error, expected) in failures {
        assert_eq!(error.to_string(), expected);
        assert!(error.to_string().starts_with(error.message_id().as_str()));
    }
}

#[test]
fn an_integration_error_displays_its_fault_id_and_its_detail() {
    for fault in [
        IntegrationFault::DataDirectoryUnknown,
        IntegrationFault::Files,
        IntegrationFault::Interrupted,
    ] {
        let error = IntegrationError {
            fault,
            detail: "permission denied".to_owned(),
        };
        assert_eq!(
            error.to_string(),
            format!("{}: permission denied", fault.message_id().as_str())
        );

        let bare = IntegrationError {
            fault,
            detail: String::new(),
        };
        assert_eq!(bare.to_string(), fault.message_id().as_str());
    }
}

#[test]
fn an_open_error_that_names_no_folder_displays_its_catalog_id() {
    assert_eq!(
        OpenError::NotDirectory.to_string(),
        "error-ui-folder-not-directory"
    );
    let unsupported = std::io::Error::from(std::io::ErrorKind::Unsupported);
    let text = unsupported.to_string();
    assert_eq!(OpenError::Io(unsupported).to_string(), text);
}

#[test]
fn a_runtime_failure_displays_its_id_and_its_system_detail() {
    let failure = UiRuntimeFailure {
        message_id: tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED,
        reason: "selection lost".to_owned(),
    };
    assert_eq!(
        failure.to_string(),
        "error-ui-clipboard-failed: selection lost"
    );
}

#[test]
fn an_unavailable_reason_displays_stable_technical_text() {
    assert_eq!(
        UiUnavailableReason::NotCompiled.to_string(),
        "not compiled in"
    );
    assert_eq!(UiUnavailableReason::NoDisplay.to_string(), "no display");

    let provider = |args| UiUnavailableReason::Provider {
        provider: UiProviderId::GTK,
        reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_TOO_OLD,
        args,
    };
    assert_eq!(
        provider(Vec::new()).to_string(),
        "error-ui-provider-adwaita-too-old"
    );
    assert_eq!(
        provider(vec![
            ("version", "4.1".to_owned()),
            ("need", "4.18".to_owned())
        ])
        .to_string(),
        "error-ui-provider-adwaita-too-old (version=4.1, need=4.18)"
    );

    assert_eq!(
        UiUnavailableReason::PluginMissing {
            path: "/p/lib.so".to_owned()
        }
        .to_string(),
        "no UI plugin at /p/lib.so"
    );
    assert_eq!(
        UiUnavailableReason::PluginCannotLoad {
            path: "/p/lib.so".to_owned(),
            error: UI_PLUGIN_ENTRY_NO_HEADER.to_owned()
        }
        .to_string(),
        format!("cannot load UI plugin /p/lib.so: {UI_PLUGIN_ENTRY_NO_HEADER}")
    );
    assert_eq!(
        UiUnavailableReason::PluginMismatch {
            path: "/p/lib.so".to_owned(),
            expected: "abi 2".to_owned(),
            found: "abi 1".to_owned()
        }
        .to_string(),
        "UI plugin /p/lib.so is abi 1, this build needs abi 2"
    );
    assert_eq!(
        UiUnavailableReason::PluginUnsafeLocation {
            path: "/p/lib.so".to_owned(),
            fault: LocationFault::ForeignOwner
        }
        .to_string(),
        "UI plugin location /p/lib.so is not trusted: owned by another user"
    );
    assert_eq!(
        UiUnavailableReason::NotTheDesktopToolkit {
            desktop: "KDE".to_owned()
        }
        .to_string(),
        "not the toolkit of the KDE desktop"
    );
    assert_eq!(
        UiUnavailableReason::NotTheDesktopToolkit {
            desktop: String::new()
        }
        .to_string(),
        "not the toolkit of the session desktop (none named)"
    );
}

#[test]
fn the_translated_text_still_comes_from_the_localizer() {
    let error = NotificationError::DeliveryFailed("no session bus".to_owned());
    let portuguese = error.text(&Localizer::with_locale("pt-BR"));
    assert_ne!(portuguese, error.to_string());
    assert!(portuguese.contains("no session bus"));

    let autostart = AutostartError::ApprovalRequired;
    assert_ne!(
        autostart.text(&Localizer::with_locale("en")),
        autostart.to_string()
    );
}

#[test]
fn a_ui_runtime_error_displays_its_id_and_renders_lazily() {
    let unsupported = UiRuntimeError::Unsupported;
    assert_eq!(unsupported.to_string(), "error-app-platform-unsupported");
    let en_unsupported = unsupported.text(&Localizer::with_locale("en"));
    let pt_unsupported = unsupported.text(&Localizer::with_locale("pt-BR"));
    assert_ne!(en_unsupported, unsupported.to_string());
    assert_ne!(en_unsupported, pt_unsupported);

    let catalog = UiRuntimeError::catalog_with(
        tessera_i18n::ids::ERROR_UI_MACOS_STATUS_SYMBOL_MISSING,
        vec![("name", "gearshape".to_owned())],
    );
    assert_eq!(
        catalog.to_string(),
        "error-ui-macos-status-symbol-missing: name=gearshape"
    );
    let en_catalog = catalog.text(&Localizer::with_locale("en"));
    let pt_catalog = catalog.text(&Localizer::with_locale("pt-BR"));
    assert!(en_catalog.contains("gearshape"), "{en_catalog}");
    assert!(pt_catalog.contains("gearshape"), "{pt_catalog}");
    assert_ne!(en_catalog, pt_catalog);
    assert!(!en_catalog.contains("error-ui-macos-status-symbol-missing"));
    assert!(!pt_catalog.contains("error-ui-macos-status-symbol-missing"));
}
