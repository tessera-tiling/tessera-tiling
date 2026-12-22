// SPDX-License-Identifier: GPL-3.0-or-later
//! The wire form of the preferences session: the model the daemon owns and the changes a
//! remote window sends back. The envelope is versioned and refuses what it does not know.

use tessera_i18n::Localizer;
use tessera_ui::extension::FeatureGate;
use tessera_ui::preferences::wire::{
    WIRE_VERSION, WireError, decode_change, decode_model, encode_change, encode_model,
};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.tiling_enabled = true;
    model.main_pane_count = 3;
    model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
    model
}

fn samples() -> Vec<PreferencesChange> {
    use tessera_core::layout::LayoutId;
    use tessera_settings::{ThemePreference, UiStyle};
    vec![
        PreferencesChange::OpenPreferences,
        PreferencesChange::OpenLogFolder,
        PreferencesChange::SaveNow,
        PreferencesChange::ReevaluateWindows,
        PreferencesChange::ReloadConfiguration,
        PreferencesChange::RegisterShortcuts,
        PreferencesChange::Quit,
        PreferencesChange::CycleLayout { forward: false },
        PreferencesChange::SetPadding(12),
        PreferencesChange::SetWindowResizeStep(2.5),
        PreferencesChange::SetTilingEnabled(true),
        PreferencesChange::SelectLayout(LayoutId::Tall),
        PreferencesChange::SetCommandShortcut {
            command: "toggle-tiling".to_owned(),
            accelerator: "Ctrl+Alt+T".to_owned(),
        },
        PreferencesChange::SetMcpAllowedTools(vec!["a".to_owned(), "b".to_owned()]),
        PreferencesChange::SetTheme(ThemePreference::default()),
        PreferencesChange::SetUiStyle(UiStyle::default()),
        PreferencesChange::SetLanguage(None),
        PreferencesChange::SetLanguage(Some("pt-BR")),
    ]
}

#[test]
fn a_model_survives_the_wire_unchanged() {
    let model = model();
    let text = encode_model(&model);
    let back = decode_model(&text).expect("the model decodes");
    assert_eq!(back, model);
}

#[rstest::rstest]
#[case::available(FeatureGate::Available, serde_json::Value::Null)]
#[case::locked(FeatureGate::Locked, serde_json::json!({"status": {"Free": "Absent"}}))]
#[case::unsupported(FeatureGate::Unsupported, serde_json::json!([1, "two", null]))]
fn the_gate_and_the_extension_state_survive_the_wire(
    #[case] gate: FeatureGate,
    #[case] extension: serde_json::Value,
) {
    let mut model = model();
    model.custom_layouts = gate;
    model.extension = extension;
    let back = decode_model(&encode_model(&model)).expect("the model decodes");
    assert_eq!(
        (back.custom_layouts, back.extension),
        (model.custom_layouts, model.extension)
    );
}

#[test]
fn every_change_kind_survives_the_wire_unchanged() {
    for change in samples() {
        let text = encode_change(&change);
        let back = decode_change(&text).expect("the change decodes");
        assert_eq!(back, change, "{text}");
    }
}

#[test]
fn an_envelope_of_another_version_is_refused() {
    let text = encode_model(&model()).replacen(
        &format!("\"version\":{WIRE_VERSION}"),
        &format!("\"version\":{}", WIRE_VERSION + 1),
        1,
    );
    assert!(matches!(
        decode_model(&text),
        Err(WireError::Version { found, .. }) if found == WIRE_VERSION + 1
    ));
}

#[test]
fn an_envelope_with_an_unknown_field_is_refused() {
    let text = encode_change(&PreferencesChange::Quit).replacen('{', "{\"extra\":1,", 1);
    assert!(matches!(decode_change(&text), Err(WireError::Malformed(_))));
}

#[test]
fn text_that_is_not_an_envelope_is_refused() {
    assert!(matches!(decode_model("nope"), Err(WireError::Malformed(_))));
}

#[test]
fn problems_are_derived_from_current_values() {
    use tessera_ui::preferences::problems::present_problems;
    let mut m = model();
    assert!(present_problems(&m).is_empty());
    m.debug.first_arrangement_failure = Some("timeout".into());
    m.debug.file_warnings = vec!["line 2".into()];
    m.debug.last_write_failure = Some("disk full".into());
    assert_eq!(present_problems(&m).len(), 3);
    assert_eq!(decode_model(&encode_model(&m)).unwrap(), m);
}
