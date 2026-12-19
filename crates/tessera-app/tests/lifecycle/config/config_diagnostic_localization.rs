// SPDX-License-Identifier: GPL-3.0-or-later
//! An unsupported config key surfaces as a diagnostic whose HUD wording follows each locale catalog.

use crate::config::common::capture_logs;

use tessera_app::runtime::hud_controller::report_diagnostic;
use tessera_config::load_config;
use tessera_i18n::Localizer;

#[test]
fn an_unsupported_config_key_is_reported_in_each_locale_catalog_wording() {
    let dir = tempfile::tempdir().expect("failed to create temporary directory");
    let path = dir.path().join("unsupported-key.yaml");
    std::fs::write(
        &path,
        "floating-is-blacklist: true\nfloating:\n  - id:\n      wm_class: valid_app\n      wm_clas: typo_selector\n",
    )
    .expect("failed to write temporary config fixture");
    let (_, diagnostics) = load_config(&path).expect("load config with invalid selector");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == "error-config-unsupported-key"),
        "expected error-config-unsupported-key diagnostic: {diagnostics:?}"
    );

    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        for diag in &diagnostics {
            let (_, output) = capture_logs("info", || report_diagnostic(&localizer, diag));
            assert!(
                output.contains(&localizer.text("error-config-unsupported-key")),
                "{locale} localized diagnostic message must match catalog: {output}"
            );
        }
    }
}
