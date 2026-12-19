// SPDX-License-Identifier: GPL-3.0-or-later
//! Provider log lines that carry an OS detail: each id exists in every shipped
//! catalog and renders the detail it is given.

use tessera_i18n::{Localizer, shipped_locales};

const DETAIL_LOG_IDS: &[&str] = &["log-ui-windows-tray-menu-build-failed"];

#[test]
fn provider_detail_logs_exist_in_every_locale_and_render_their_detail() {
    let locales = shipped_locales();
    assert!(locales.len() >= 10, "{locales:?}");
    for locale in locales {
        let localizer = Localizer::with_locale(locale);
        for id in DETAIL_LOG_IDS {
            let text = localizer.text_with_pairs(id, &[("detail", "E_DETAIL_7".to_owned())]);
            assert_ne!(&text, id, "{locale}: {id} is missing");
            assert!(
                text.contains("E_DETAIL_7"),
                "{locale}: {id} drops the detail: {text}"
            );
        }
    }
}

/// A runtime failure the composition root renders from `UiRuntimeFailure::reason`.
#[test]
fn macos_preferences_open_failure_renders_its_reason_in_every_locale() {
    for locale in shipped_locales() {
        let text = Localizer::with_locale(locale).text_with_pairs(
            "error-ui-macos-preferences-open",
            &[("reason", "E_REASON_7".to_owned())],
        );
        assert_ne!(text, "error-ui-macos-preferences-open", "{locale}: missing");
        assert!(
            text.contains("E_REASON_7"),
            "{locale}: drops the reason: {text}"
        );
    }
}

#[test]
fn the_status_symbol_failure_renders_its_argument_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let symbol = localizer.text_with_pairs(
            "error-ui-macos-status-symbol-missing",
            &[("name", "SYMBOL_7".to_owned())],
        );
        assert!(symbol.contains("SYMBOL_7"), "{locale}: {symbol}");
    }
}

const MACOS_PLAIN_ERROR_IDS: &[&str] = &[
    "error-ui-macos-pasteboard-refused",
    "error-ui-macos-pasteboard-unavailable",
    "error-ui-macos-preferences-unavailable",
    "error-ui-macos-preferences-main-thread",
    "error-ui-macos-preview-main-thread",
    "error-ui-macos-preview-bitmap",
    "error-ui-macos-preview-png",
    "error-ui-macos-run-loop-descriptor",
    "error-ui-macos-run-loop-source",
    "error-ui-macos-no-run-loop",
    "error-ui-macos-status-item-main-thread",
    "error-ui-macos-status-item-no-button",
    "error-notification-permission-denied",
    "error-notification-permission-pending",
    "error-notification-no-app-bundle",
];

#[test]
fn macos_native_and_notification_refusal_ids_exist_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in MACOS_PLAIN_ERROR_IDS {
            assert_ne!(&localizer.text(id), id, "{locale}: {id} is missing");
        }
    }
}

#[test]
fn preview_write_and_clipboard_failures_keep_the_system_reason_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in ["error-ui-macos-preview-write", "error-ui-clipboard-failed"] {
            let text = localizer.text_with_pairs(id, &[("reason", "disk full".to_owned())]);
            assert_ne!(text, id, "{locale}: {id} is missing");
            assert!(text.contains("disk full"), "{locale}: {id}: {text}");
        }
    }
}

#[test]
fn the_missing_status_symbol_names_the_symbol_in_every_locale() {
    let id = "error-ui-macos-status-symbol-missing";
    for locale in shipped_locales() {
        let text =
            Localizer::with_locale(locale).text_with_pairs(id, &[("name", "bolt.fill".to_owned())]);
        assert_ne!(text, id, "{locale}: {id} is missing");
        assert!(text.contains("bolt.fill"), "{locale}: {text}");
    }
}
