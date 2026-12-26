// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_app::*;
use tessera_i18n::Localizer;

/// A facet the backend lacks is the app's "unsupported" error, whatever the reason.
#[test]
fn an_unsupported_backend_operation_carries_the_unsupported_id() {
    let error = AppError::backend_operation(tessera_backend::BackendError::UnsupportedOperation {
        operation: tessera_backend::BackendOperation::WindowMove,
        reason: tessera_backend::UnsupportedReason::NotImplemented,
    });
    assert_eq!(error.message_id(), message_ids::BACKEND_UNSUPPORTED);
}

/// One id table: a running backend's failure is worded by its diagnostic
/// code, so a rejected or malformed request is the request-failed text and
/// a vanished window is the external-change text.
#[test]
fn a_backend_operation_id_is_the_one_the_diagnostic_code_names() {
    use tessera_backend::{BackendError, BackendOperation, WindowId};
    let cases = [
        (
            BackendError::protocol(BackendOperation::WindowMove, "BadWindow"),
            message_ids::OPERATION_REQUEST_FAILED,
        ),
        (
            BackendError::malformed("geometry", "negative width"),
            message_ids::OPERATION_REQUEST_FAILED,
        ),
        (
            BackendError::WindowGone {
                window: WindowId::new(7),
            },
            message_ids::OPERATION_EXTERNAL_CHANGE,
        ),
        (
            BackendError::PermissionRequired {
                operation: BackendOperation::WindowMove,
            },
            message_ids::OPERATION_PERMISSION_REQUIRED,
        ),
        (
            BackendError::CapabilityUnavailable {
                operation: BackendOperation::WindowMove,
                detail: "no session".into(),
            },
            message_ids::BACKEND_CAPABILITY_UNAVAILABLE,
        ),
    ];
    for (error, id) in cases {
        assert_eq!(AppError::backend_operation(&error).message_id(), id);
        assert_eq!(AppError::operation_diagnostic_message_id(error.code()), id);
    }
}

/// A tray failure the host refused becomes the app's tray error: the id is
/// the one every shipped catalog carries, and the reader gets prose.
#[test]
fn a_refused_tray_operation_becomes_the_app_tray_error() {
    let error = AppError::tray(&tessera_ui::tray::TrayError::ServiceUnavailable(
        tessera_ui::tray::TrayFailure::Host("the notification area refused the icon".to_owned()),
    ));
    assert_eq!(error.message_id(), message_ids::TRAY);
    assert_eq!(
        error.detail(),
        Some("the notification area refused the icon")
    );

    let en = error.render(&Localizer::with_locale("en"));
    let pt = error.render(&Localizer::with_locale("pt-BR"));
    assert!(en.contains("tray icon"), "{en}");
    assert!(pt.contains("ícone"), "{pt}");
    assert!(!en.contains(message_ids::TRAY.as_str()), "{en}");
    assert!(!pt.contains(message_ids::TRAY.as_str()), "{pt}");
    assert!(
        en.contains("the notification area refused the icon"),
        "{en}"
    );
    assert!(
        pt.contains("the notification area refused the icon"),
        "{pt}"
    );
}

/// A stopped tray service is a typed cause the app words in the reader's language.
#[test]
fn a_stopped_tray_service_is_worded_by_the_app() {
    let error = AppError::tray(&tessera_ui::tray::TrayError::ServiceUnavailable(
        tessera_ui::tray::TrayFailure::ServiceStopped,
    ));
    assert_eq!(error.message_id(), message_ids::TRAY);
    assert_eq!(error.detail(), None);

    let en = error.render(&Localizer::with_locale("en"));
    let pt = error.render(&Localizer::with_locale("pt-BR"));
    assert!(en.contains("StatusNotifierItem service stopped"), "{en}");
    assert!(!pt.contains("error-ui-freedesktop-tray-stopped"), "{pt}");
    assert_ne!(en, pt);
}

/// The catalog sentence carries no `{ $detail }`: `render` appends the detail itself, so a
/// placeholder shows up literally and the cause is printed twice.
#[test]
fn a_listener_failure_shows_its_cause_once_in_every_locale() {
    let error = AppError::with_detail(
        message_ids::MCP_LISTEN_FAILED,
        "Read-only file system (os error 30)",
    );
    for locale in tessera_i18n::shipped_locales() {
        let text = error.render(&Localizer::with_locale(locale));
        assert!(!text.contains("$detail"), "{locale}: {text}");
        assert_eq!(
            text.matches("Read-only file system").count(),
            1,
            "{locale}: {text}"
        );
    }
}

/// A write failure is flagged by its typed `ConfigError`, not by its message id.
#[test]
fn is_config_save_follows_the_typed_config_error() {
    use tessera_config::ConfigError;
    let path = std::path::PathBuf::from("/tmp/tessera.yaml");
    let io = || std::io::Error::other("disk full");
    let writes = [
        ConfigError::NotEditableInPlace,
        ConfigError::ChangedDuringSave { path: path.clone() },
        ConfigError::Save {
            path: path.clone(),
            source: io(),
        },
    ];
    for failure in &writes {
        assert!(
            AppError::config_save(failure).is_config_save(),
            "{failure:?}"
        );
    }
    let refusals = [
        ConfigError::Read {
            path: path.clone(),
            source: io(),
        },
        ConfigError::Parse {
            line: None,
            path,
            message: "bad".to_owned(),
        },
    ];
    for failure in &refusals {
        assert!(
            !AppError::config_error(failure).is_config_save(),
            "{failure:?}"
        );
    }
    assert!(!AppError::new(message_ids::CONFIG_PATH).is_config_save());
}

#[test]
fn ui_runtime_catalog_error_renders_lazily() {
    let runtime_error = tessera_ui::UiRuntimeError::catalog_with(
        tessera_i18n::ids::ERROR_UI_MACOS_STATUS_SYMBOL_MISSING,
        vec![("name", "gearshape".to_owned())],
    );
    let app_error = AppError::ui_runtime(message_ids::GTK, &runtime_error);
    assert_eq!(app_error.detail(), None);
    let en = app_error.render(&Localizer::with_locale("en"));
    let pt = app_error.render(&Localizer::with_locale("pt-BR"));
    assert!(en.contains("gearshape"), "{en}");
    assert!(pt.contains("gearshape"), "{pt}");
    assert_ne!(en, pt);
    assert!(!en.contains("error-ui-"), "{en}");
    assert!(!pt.contains("error-ui-"), "{pt}");
}

/// An error exits with the status an extension gave it; every other failure exits with 1.
#[test]
fn only_an_explicit_status_changes_the_exit_status() {
    use tessera_i18n::ids;
    assert_eq!(
        AppError::new(ids::ERROR_PRO_REQUIRED)
            .with_exit_status(Some(4))
            .exit_code(),
        4
    );
    assert_eq!(
        AppError::new(ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE).exit_code(),
        1
    );
    assert_eq!(AppError::new(message_ids::COMMAND).exit_code(), 1);
}

/// The start-up failures are worded the same whichever toolkit draws the interface.
#[test]
fn a_start_up_failure_names_no_toolkit() {
    for locale in tessera_i18n::shipped_locales() {
        for id in [message_ids::GTK, message_ids::APPLICATION_ID] {
            let text = AppError::new(id).render(&Localizer::with_locale(locale));
            assert!(!text.contains("GTK"), "{locale}: {text}");
        }
    }
}
