// SPDX-License-Identifier: GPL-3.0-or-later
//! Each typed extension-integrity fault maps to its own localized message.

use std::path::PathBuf;

use tessera_app::AppError;
use tessera_app::message_ids;
use tessera_backend::registry::ExtensionIntegrityFault;
use tessera_backend::{BackendError, IntegrationKind, UnavailableReason};
use tessera_i18n::Localizer;

const LOCALES: [&str; 2] = ["en", "pt-BR"];

fn render(reason: UnavailableReason, locale: &str) -> String {
    AppError::backend_start_error(&BackendError::UnavailableBackend {
        id: tessera_backend::BackendSlug::new("xfwm4"),
        reason,
    })
    .render(&Localizer::with_locale(locale))
}

fn faults() -> [(ExtensionIntegrityFault, tessera_i18n::Message); 3] {
    let path = PathBuf::from("/x/extension.js");
    [
        (
            ExtensionIntegrityFault::Drifted { path: path.clone() },
            message_ids::GNOME_EXTENSION_DRIFTED,
        ),
        (
            ExtensionIntegrityFault::Missing { path: path.clone() },
            message_ids::GNOME_EXTENSION_MISSING,
        ),
        (
            ExtensionIntegrityFault::Unreadable {
                path,
                cause: "denied".to_owned(),
            },
            message_ids::GNOME_EXTENSION_UNREADABLE,
        ),
    ]
}

#[test]
fn each_installed_copy_fault_has_its_own_localized_message() {
    for (fault, id) in faults() {
        let reason = UnavailableReason::ExtensionIntegrity(fault);
        for locale in LOCALES {
            let localizer = Localizer::with_locale(locale);
            let text = render(reason.clone(), locale);
            assert!(
                text.contains(
                    &localizer.text_with_pairs(id, &[("detail", "/x/extension.js".to_owned())])
                ),
                "{text}"
            );
            assert!(!text.contains("error-app-"), "id leaked: {text}");
        }
    }
}

#[test]
fn the_unreadable_cause_reaches_the_message() {
    let (fault, _) = faults().into_iter().nth(2).expect("unreadable fault");
    let text = render(UnavailableReason::ExtensionIntegrity(fault), "en");
    assert!(text.contains("denied"), "{text}");
}

#[test]
fn a_peer_detail_keeps_the_generic_unverified_message() {
    let text = render(
        UnavailableReason::PeerUnverified {
            kind: IntegrationKind::ShellExtension,
            detail: "peer pid 7 is not gnome-shell".to_owned(),
        },
        "en",
    );
    assert!(text.contains("not verified"), "{text}");
    assert!(text.contains("peer pid 7 is not gnome-shell"), "{text}");
}
