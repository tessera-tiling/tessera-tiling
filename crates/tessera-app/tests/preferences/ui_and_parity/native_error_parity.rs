// SPDX-License-Identifier: GPL-3.0-or-later
//! Parity tests for native error formatting, cross-locale rendering,
//! underlying error sources, and deterministic exit code mapping.

use std::path::{Path, PathBuf};
use std::process::Output;

use tessera_app_test_support::harness::cli;

use cli::isolated_command;

use tessera_app::{AppError, ProcessLanguage, fatal_message_in, message_ids};
use tessera_backend::{
    BackendError, BackendOperation, DecorationRefusal, UnavailableReason, WindowId,
};
use tessera_config::ConfigError;
use tessera_i18n::{Localizer, shipped_locales};

/// The fatal message before the controller applies a language: the environment answers.
fn fatal_message(error: &AppError) -> String {
    tessera_app::fatal_message(error, &ProcessLanguage::default())
}

/// Message ids of the app sources that need Fluent arguments, so they are
/// formatted with `text_with` instead of the unparameterized `AppError::render` / `fatal_message`.
const PARAMETERIZED_APP_IDS: &[tessera_i18n::Message] = &[
    message_ids::OBSERVATION_WINDOW_FAILED,
    message_ids::OBSERVATION_OUTPUT_FAILED,
    message_ids::CONFIG_MIGRATED,
    message_ids::CONFIG_LINKED,
    message_ids::CONFIG_DUPLICATE,
    message_ids::UNSUPPORTED_NOT_IMPLEMENTED,
    message_ids::UNSUPPORTED_OUTPUT_NOT_CONNECTED,
    message_ids::UNSUPPORTED_ATTRIBUTE_NOT_SETTABLE,
    message_ids::UNSUPPORTED_ATTRIBUTE_UNSUPPORTED,
    message_ids::UNSUPPORTED_PLATFORM_CALL,
    message_ids::UNSUPPORTED_NOT_APPLIED,
    message_ids::UI_PROVIDER,
    message_ids::UI_PROVIDER_FALLBACK,
    message_ids::DEBUG_CONFIG_LOADED,
    message_ids::DEBUG_DESKTOPS,
    message_ids::MCP_LISTEN_FAILED,
    message_ids::DEBUG_CONFIG_INVALID,
    message_ids::DEBUG_UI_NONE,
    message_ids::DEBUG_UI_OVERRIDE_UNUSED,
    message_ids::UNAVAILABLE_WRONG_WM,
    message_ids::UNAVAILABLE_WM_QUERY_FAILED,
    message_ids::UNAVAILABLE_MISSING_OPERATION,
    message_ids::UNAVAILABLE_INSPECTION_FAILED,
    message_ids::UNAVAILABLE_WIN32_CLIENT,
    message_ids::UNAVAILABLE_KWIN_SCRIPT_INCOMPATIBLE,
    message_ids::UNAVAILABLE_GNOME_EXTENSION_INCOMPATIBLE,
    message_ids::UNAVAILABLE_GNOME_EXTENSION_UNVERIFIED,
    message_ids::GNOME_EXTENSION_DRIFTED,
    message_ids::GNOME_EXTENSION_MISSING,
    message_ids::GNOME_EXTENSION_UNREADABLE,
    message_ids::UNAVAILABLE_GNOME_EXTENSION_REFUSED_PEER,
    message_ids::UNAVAILABLE_KWIN_PEER_UNVERIFIED,
    message_ids::DEGRADED_PHYSICAL_OUTPUTS,
    message_ids::UI_UNAVAILABLE_PLUGIN_MISSING,
    message_ids::UI_UNAVAILABLE_PLUGIN_CANNOT_LOAD,
    message_ids::UI_UNAVAILABLE_PLUGIN_MISMATCH,
    message_ids::UI_UNAVAILABLE_PLUGIN_UNSAFE,
    message_ids::UI_UNAVAILABLE_NOT_DESKTOP_TOOLKIT,
    message_ids::ERROR_PREFIX,
    message_ids::PROFILE_NOT_FOUND,
];

fn run_tessera(arguments: &[&str], locale: &str, temp_dir: &Path) -> Output {
    let mut cmd = isolated_command(
        tessera_app_test_support::harness::cli::cli_test_binary(),
        locale,
        temp_dir,
    );
    cmd.args(arguments);
    cmd.output().expect("launch tessera binary")
}

#[test]
fn test_every_app_error_variant_and_message_produces_non_empty_localized_fatal_message() {
    let ids = message_ids::ALL;
    assert!(!ids.is_empty(), "the app must declare error ids");

    for id in ids {
        if PARAMETERIZED_APP_IDS.contains(id) {
            // These messages require Fluent arguments and are formatted by debug_cli / wiring
            continue;
        }

        // Without detail
        let err_no_detail = AppError::new(*id);
        assert_eq!(err_no_detail.message_id(), *id);
        assert_eq!(err_no_detail.detail(), None);

        let msg = fatal_message(&err_no_detail);
        assert!(
            !msg.trim().is_empty(),
            "fatal_message produced empty string for message_id {id}"
        );
        assert!(
            !msg.ends_with(": "),
            "message without detail should not have trailing delimiter: {msg}"
        );

        // With detail
        let detail_sample = "test-diagnostic-detail";
        let err_with_detail = AppError::with_detail(*id, detail_sample);
        assert_eq!(err_with_detail.message_id(), *id);
        assert_eq!(err_with_detail.detail(), Some(detail_sample));

        let msg_detail = fatal_message(&err_with_detail);
        assert!(
            !msg_detail.trim().is_empty(),
            "fatal_message with detail produced empty string for message_id {id}"
        );
        assert!(
            msg_detail.ends_with(&format!(": {detail_sample}")),
            "detail must be appended at end: {msg_detail}"
        );

        // Display trait implementation (thiserror)
        let display_no_detail = err_no_detail.to_string();
        assert_eq!(display_no_detail, id.as_str());

        let display_with_detail = err_with_detail.to_string();
        assert_eq!(display_with_detail, format!("{id}: {detail_sample}"));
    }

    let backend_start_err = AppError::backend_start("socket connect failed");
    assert_eq!(backend_start_err.message_id(), message_ids::BACKEND);
    assert_eq!(backend_start_err.detail(), Some("socket connect failed"));
    let start_msg = fatal_message(&backend_start_err);
    assert!(start_msg.ends_with(": socket connect failed"));

    let backend_runtime_err = AppError::backend_runtime("io loop broke");
    assert_eq!(
        backend_runtime_err.message_id(),
        message_ids::BACKEND_RUNTIME
    );
    assert_eq!(backend_runtime_err.detail(), Some("io loop broke"));
    let runtime_msg = fatal_message(&backend_runtime_err);
    assert!(runtime_msg.ends_with(": io loop broke"));

    let unsupported_op = BackendError::UnsupportedOperation {
        operation: BackendOperation::WorkspaceActivate,
        reason: tessera_backend::UnsupportedReason::NotImplemented,
    };
    let op_unsupported_err = AppError::backend_operation(&unsupported_op);
    assert_eq!(
        op_unsupported_err.message_id(),
        message_ids::BACKEND_UNSUPPORTED
    );
    assert_eq!(
        op_unsupported_err.detail(),
        Some(unsupported_op.to_string().as_str())
    );
    // The reader's sentence comes from the catalog, not from the English detail.
    let unsupported_pt = fatal_message_in(&op_unsupported_err, Some("pt-BR"));
    assert!(
        unsupported_pt.contains("não está implementada"),
        "{unsupported_pt}"
    );
    assert!(
        !unsupported_pt.contains("is unsupported here"),
        "{unsupported_pt}"
    );
    let unsupported_en = fatal_message_in(&op_unsupported_err, Some("en"));
    assert!(
        unsupported_en.contains("is not implemented by this adapter"),
        "{unsupported_en}"
    );

    let window_gone = BackendError::WindowGone {
        window: WindowId::new(42),
    };
    let op_runtime_err = AppError::backend_operation(&window_gone);
    assert_eq!(
        op_runtime_err.message_id(),
        message_ids::OPERATION_EXTERNAL_CHANGE
    );
    assert_eq!(
        op_runtime_err.detail(),
        Some(window_gone.to_string().as_str())
    );
    let runtime_message = fatal_message(&op_runtime_err);
    assert!(
        runtime_message.contains(&window_gone.to_string()),
        "{runtime_message}"
    );
    assert_ne!(runtime_message, window_gone.to_string());

    let op_custom_detail = AppError::backend_operation_with_detail(&window_gone, "window vanished");
    assert_eq!(
        op_custom_detail.message_id(),
        message_ids::OPERATION_EXTERNAL_CHANGE
    );
    assert_eq!(op_custom_detail.detail(), Some("window vanished"));
    assert!(fatal_message(&op_custom_detail).ends_with(": window vanished"));
}

#[test]
fn test_formatting_parity_across_en_and_pt_br_locales() {
    for id in message_ids::ALL {
        if PARAMETERIZED_APP_IDS.contains(id) {
            continue;
        }

        let err_no_detail = AppError::new(*id);
        let msg_en = fatal_message_in(&err_no_detail, Some("en"));
        let msg_pt = fatal_message_in(&err_no_detail, Some("pt-BR"));
        let msg_none = fatal_message_in(&err_no_detail, None);

        assert!(
            !msg_en.trim().is_empty(),
            "en fatal_message_in must not be empty for {id}"
        );
        assert!(
            !msg_pt.trim().is_empty(),
            "pt-BR fatal_message_in must not be empty for {id}"
        );
        assert!(
            !msg_none.trim().is_empty(),
            "None fatal_message_in must not be empty for {id}"
        );

        let detail = "diagnostic-payload-123";
        let err_with_detail = AppError::with_detail(*id, detail);
        let msg_en_detail = fatal_message_in(&err_with_detail, Some("en"));
        let msg_pt_detail = fatal_message_in(&err_with_detail, Some("pt-BR"));

        assert!(
            msg_en_detail.ends_with(&format!(": {detail}")),
            "en message must end with detail: {msg_en_detail}"
        );
        assert!(
            msg_pt_detail.ends_with(&format!(": {detail}")),
            "pt-BR message must end with detail: {msg_pt_detail}"
        );
    }
}

#[test]
fn test_underlying_error_sources_format_without_panicking() {
    // 1. std::io::Error sources
    let io_kinds = [
        std::io::ErrorKind::NotFound,
        std::io::ErrorKind::PermissionDenied,
        std::io::ErrorKind::ConnectionRefused,
        std::io::ErrorKind::ConnectionReset,
        std::io::ErrorKind::BrokenPipe,
        std::io::ErrorKind::UnexpectedEof,
        std::io::ErrorKind::AlreadyExists,
    ];

    for kind in io_kinds {
        let io_err = std::io::Error::from(kind);
        let err = AppError::with_detail(message_ids::CONFIG_LOAD, io_err.to_string());
        for locale in [Some("en"), Some("pt-BR"), None] {
            let rendered = fatal_message_in(&err, locale);
            assert!(!rendered.trim().is_empty());
            assert!(rendered.contains(&io_err.to_string()));
        }

        let backend_io_err = AppError::backend_start(&io_err);
        let rendered_backend = fatal_message(&backend_io_err);
        assert!(!rendered_backend.trim().is_empty());
        assert!(rendered_backend.contains(&io_err.to_string()));
    }

    // 2. ConfigError sources
    let dummy_path = PathBuf::from("/etc/tessera/tessera.yml");
    let dummy_io = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "access denied");
    let config_errors = [
        ConfigError::NotFound {
            path: dummy_path.clone(),
        },
        ConfigError::Read {
            path: dummy_path.clone(),
            source: std::io::Error::new(std::io::ErrorKind::NotFound, "file missing"),
        },
        ConfigError::Parse {
            line: None,
            path: dummy_path.clone(),
            message: "invalid YAML sequence at line 5 column 10".into(),
        },
        ConfigError::Serialize {
            message: "serialization buffer overflow".into(),
        },
        ConfigError::Save {
            path: dummy_path,
            source: dummy_io,
        },
        ConfigError::NotEditableInPlace,
        ConfigError::SavedUnsynced {
            path: std::path::PathBuf::from("target.yml"),
            source: std::io::Error::other("fsync failed"),
            text: String::new(),
        },
        ConfigError::ChangedDuringSave {
            path: std::path::PathBuf::from("target.yml"),
        },
    ];

    for config_err in &config_errors {
        let err = AppError::with_detail(message_ids::CONFIG_LOAD, config_err.to_string());
        for locale in [Some("en"), Some("pt-BR"), None] {
            let rendered = fatal_message_in(&err, locale);
            assert!(!rendered.trim().is_empty());
            assert!(rendered.contains(&config_err.to_string()));
        }
    }

    // 3. BackendError sources
    let backend_errors = [
        BackendError::UnsupportedBackend {
            id: tessera_backend::BackendSlug::new("xfwm4"),
        },
        BackendError::UnavailableBackend {
            id: tessera_backend::BackendSlug::new("xfwm4"),
            reason: UnavailableReason::DisplayConnectionFailed,
        },
        BackendError::NoAvailableBackend {
            reasons: vec![(
                tessera_backend::BackendSlug::new("xfwm4"),
                UnavailableReason::DisplayConnectionFailed,
            )],
        },
        BackendError::missing_required_operation(
            tessera_backend::BackendSlug::new("xfwm4"),
            BackendOperation::WindowGeometryRead,
        ),
        BackendError::UnsupportedOperation {
            operation: BackendOperation::DecorationSet,
            reason: tessera_backend::UnsupportedReason::NotImplemented,
        },
        BackendError::Malformed {
            property: "_NET_ACTIVE_WINDOW".into(),
            detail: "length mismatch".into(),
        },
        BackendError::protocol(BackendOperation::WindowMove, "BadWindow 0xdeadbeef"),
        BackendError::WindowGone {
            window: WindowId::new(12345),
        },
        BackendError::DecorationsRefused {
            window: WindowId::new(67890),
            reason: DecorationRefusal::ClientSide,
        },
    ];

    for backend_err in &backend_errors {
        let app_err = AppError::backend_operation(backend_err);
        for locale in [Some("en"), Some("pt-BR"), None] {
            let rendered = fatal_message_in(&app_err, locale);
            assert!(!rendered.trim().is_empty());
            // An unsupported operation is worded from its typed reason, so its
            // English `Display` never reaches the reader.
            if !matches!(backend_err, BackendError::UnsupportedOperation { .. }) {
                assert!(rendered.contains(&backend_err.to_string()));
            }
        }
    }

    // 5. Extreme diagnostic edge cases
    let extreme_details = [
        "",         // empty detail
        "   ",      // whitespace only
        "\n\t\r\n", // control characters
        "multiline\ndetail\nwith\nnewlines",
        "special chars: 🚀 <xml> {json} 'quotes' \"double\" & symbols!",
        "accented: áéíóú çãõ àèìòù ñ",
        "japanese: 画面レイアウトエラー",
        "arabic: خطأ في التخطيط",
    ];

    for detail in extreme_details {
        let err = AppError::with_detail(message_ids::COMMAND, detail);
        for locale in [Some("en"), Some("pt-BR"), None] {
            let rendered = fatal_message_in(&err, locale);
            assert!(!rendered.trim().is_empty());
            if !detail.is_empty() {
                assert!(rendered.ends_with(&format!(": {detail}")));
            }
        }
    }

    // Giant 50KB diagnostic payload
    let giant_detail = "X".repeat(50_000);
    let giant_err = AppError::with_detail(message_ids::COMMAND, &giant_detail);
    let rendered_giant = fatal_message(&giant_err);
    assert!(!rendered_giant.trim().is_empty());
    assert!(rendered_giant.ends_with(&format!(": {giant_detail}")));
}

#[test]
fn test_deterministic_error_exit_codes() {
    let failure_cases: Vec<(&[&str], tessera_i18n::Message)> = vec![
        (&["--not-a-valid-argument"], message_ids::USAGE),
        (&["--silent"], message_ids::USAGE),
        (&["--replace"], message_ids::USAGE),
        (&["--replace", "--verbose"], message_ids::USAGE),
        (&["--replace", "--preferences"], message_ids::USAGE),
        (&["--silent", "--preferences"], message_ids::USAGE),
        (&["--preferences", "--silent"], message_ids::USAGE),
        (&["--config", "/tmp/nonexistent.yml"], message_ids::USAGE),
        (
            &["--preferences", "--service", "status"],
            message_ids::USAGE,
        ),
        (
            &["--service", "status", "--preferences"],
            message_ids::USAGE,
        ),
    ];

    for (args, expected_id) in &failure_cases {
        for locale in shipped_locales() {
            let expected_text = Localizer::with_locale(locale).text(expected_id);

            let temp = tempfile::tempdir().expect("create temp dir");
            let output = run_tessera(args, locale, temp.path());

            assert_eq!(
                output.status.code(),
                Some(1),
                "`tessera {}` in locale {locale} must deterministically exit with status code 1",
                args.join(" ")
            );
            assert!(
                output.stdout.is_empty(),
                "`tessera {}` in locale {locale} must produce empty stdout, got: {:?}",
                args.join(" "),
                String::from_utf8_lossy(&output.stdout)
            );

            let stderr = String::from_utf8(output.stderr).expect("valid utf-8 stderr");
            assert!(
                stderr.starts_with("tessera: "),
                "stderr must start with 'tessera: ', got: {stderr}"
            );
            assert!(
                stderr.contains(&expected_text),
                "stderr must contain localized error text {expected_text:?}, got: {stderr}"
            );
            if matches!(args[0], "--silent" | "--replace") {
                assert!(
                    !temp.path().join("config").exists(),
                    "a usage error must not create the config directory"
                );
            }
        }
    }
}

#[test]
fn test_every_unavailable_reason_is_translated_in_pt_br() {
    let reasons = [
        UnavailableReason::DisplayConnectionFailed,
        UnavailableReason::DisplayScreenMissing,
        UnavailableReason::ProtocolAtomsUnavailable,
        UnavailableReason::WindowManagerCheckAbsent,
        UnavailableReason::WrongWindowManager {
            expected: "xfwm4",
            found: "kwin".into(),
        },
        UnavailableReason::WindowManagerQueryFailed {
            detail: "timeout".into(),
        },
        UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension,
        },
        UnavailableReason::IntegrationIncompatible {
            kind: tessera_backend::IntegrationKind::ShellExtension,
            detail: "protocol 2".into(),
        },
        UnavailableReason::PeerUnverified {
            kind: tessera_backend::IntegrationKind::ShellExtension,
            detail: "extension.js differs".into(),
        },
        UnavailableReason::PeerRefused {
            kind: tessera_backend::IntegrationKind::ShellExtension,
            detail: "Controller already attached".into(),
        },
        UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript,
        },
        UnavailableReason::IntegrationIncompatible {
            kind: tessera_backend::IntegrationKind::CompositorScript,
            detail: "protocol 2 plugin tessera-kwin-wayland".into(),
        },
        UnavailableReason::PeerUnverified {
            kind: tessera_backend::IntegrationKind::CompositorScript,
            detail: ":1.42 does not own org.kde.KWin".into(),
        },
        UnavailableReason::MissingRequiredOperation {
            operation: BackendOperation::WindowGeometryRead,
        },
        UnavailableReason::InspectionSessionFailed {
            detail: "no display".into(),
        },
        UnavailableReason::ClientStartFailed {
            detail: "no hooks".into(),
        },
    ];

    let en = Localizer::with_locale("en");
    let pt = Localizer::with_locale("pt-BR");

    for reason in reasons {
        let english = reason.to_string();
        let error = AppError::backend_start_error(&BackendError::UnavailableBackend {
            id: tessera_backend::BackendSlug::new("xfwm4"),
            reason,
        });
        let pt_text = error.render(&pt);
        let en_text = error.render(&en);
        assert!(
            !en_text.is_empty() && !en_text.contains("error-app-"),
            "en render must be translated text, not a message id, got: {en_text}"
        );
        assert!(
            !pt_text.contains("error-app-"),
            "pt-BR render must be translated text, not a message id, got: {pt_text}"
        );
        assert_ne!(
            pt_text,
            error.render(&en),
            "pt-BR must translate reason {english:?}"
        );
        assert!(
            !pt_text.contains(&english),
            "pt-BR render must not contain the English reason {english:?}, got: {pt_text}"
        );
    }
}
