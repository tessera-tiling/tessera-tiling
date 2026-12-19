// SPDX-License-Identifier: GPL-3.0-or-later
//! A QML file that fails to load reports why: Qt's own error text, not just that it failed.

use crate::support;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim::{self, ShimError};

pub const TESTS: &[(&str, fn())] = &[
    (
        "a_missing_qml_module_is_reported_by_name",
        a_missing_qml_module_is_reported_by_name,
    ),
    (
        "no_engine_failure_message_uses_the_active_locale",
        no_engine_failure_message_uses_the_active_locale,
    ),
];

fn a_missing_qml_module_is_reported_by_name() {
    if let Some(reason) = support::unrun_reason() {
        reason.skip("shim_load");
        return;
    }
    let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
        support::skip_test("shim_load", "Qt could not start offscreen");
        return;
    };
    let dir = tempfile::tempdir().expect("temp dir");
    let file = dir.path().join("Absent.qml");
    std::fs::write(
        &file,
        "import QtQuick\nimport org.kde.tessera.absent\nItem {}\n",
    )
    .expect("write the QML file");
    let url = format!("file://{}", file.display());

    let error = shim::load_with(&url, &[]).expect_err("a missing module must not load");
    let ShimError::Load(text) = &error else {
        panic!("expected a load error, got {error:?}");
    };
    assert!(text.contains("is not installed"), "Qt's text: {text}");
    assert!(text.contains("org.kde.tessera.absent"), "Qt's text: {text}");
}

/// The failure message the shim maps from the C++ id follows the active locale.
///
/// (The matching `load_with` failure cannot be forced through the guarded Rust API:
/// `load_with` asserts the runtime owns the thread, and `app_new` builds the engine,
/// so the variant is constructed directly here.)
fn no_engine_failure_message_uses_the_active_locale() {
    if let Some(reason) = support::unrun_reason() {
        reason.skip("shim_load");
        return;
    }
    let error = ShimError::EngineNotRunning;
    let texts: Vec<String> = ["en", "de"]
        .into_iter()
        .map(|locale| {
            let localizer = tessera_i18n::Localizer::with_locale(locale);
            let text = error.text(&localizer);
            assert!(!text.is_empty(), "{locale} words are never empty");
            assert_ne!(text, error.to_string(), "{locale} resolves the id to words");
            text
        })
        .collect();
    assert_ne!(texts[0], texts[1], "the catalogs hold distinct words");
}
