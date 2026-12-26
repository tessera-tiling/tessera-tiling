// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests: the shortcuts panel.

use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::panel::Panel;

mod contrast;
mod held_keys;
mod key_pairs;
mod pictures;
mod presentation;
mod refused_keys;
mod session;
mod text_room;

const LOCALES: [&str; 10] = [
    "de", "en", "es", "fr", "it", "ja", "ko", "pt-BR", "ru", "zh-CN",
];

/// The panel of a session with the default shortcuts, three monitors and four workspaces.
fn panel(locale: &str) -> Panel {
    let l = Localizer::with_locale(locale);
    Panel::build(&PreferencesModel::new(&l), &l, 3, 4, "tall", [10, 132, 255])
}

#[test]
fn shortcuts_panel_rejects_drift_in_every_observed_property() {
    use tessera_ui_test_support::conformance::{check_guide_dump, guide_dump};
    let model = panel("en");
    let mut held = model.clone();
    held.held = model.bands[0].chord;
    let dump = guide_dump(
        &model.title,
        &model.scene(&[]),
        &held.scene(&[]),
        &["held", "released", "change", "closed"],
    );
    check_guide_dump(&model, &dump).unwrap();
    assert_eq!(
        dump["idle"]["cells"][0].get("line"),
        Some(&serde_json::Value::Null)
    );
    for state in ["idle", "held", "released"] {
        for key in ["role", "title"] {
            let mut bad = dump.clone();
            bad[state][key] = "wrong".into();
            assert!(check_guide_dump(&model, &bad).is_err(), "{state} {key}");
        }
        for key in [
            "text", "name", "width", "height", "size", "ink", "fill", "line", "edit", "radius",
            "x", "y",
        ] {
            let mut bad = dump.clone();
            bad[state]["cells"][0][key] = "wrong".into();
            assert!(check_guide_dump(&model, &bad).is_err(), "{state} {key}");
        }
    }
    let mut bad = dump;
    bad["events"][2] = "closed".into();
    assert!(check_guide_dump(&model, &bad).is_err());
}
