// SPDX-License-Identifier: GPL-3.0-or-later
//! The `profiles` list: decoding, per-profile diagnostics, preservation on
//! save, and the overlay layered between the file and the CLI overrides.

use tessera_config::{ConfigOverrides, save_config};
use tessera_core::layout::LayoutId;
use tessera_core::model::{IdentityField, RuleSelector};
use tessera_core::profiles::{Condition, NetworkCondition, OutputsCondition, Weekday};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::{FloatingBundle, ProfileOverlay};

use crate::support::TempConfig;

const PROFILES: &str = "\
window-margin-size: 8
# Profiles follow the desk.
profiles:
  - name: docked
    priority: 20
    when:
      outputs: { connected-all: [DP-1, DP-2] }
    set:
      layouts: [wide, tall]
      output-layouts: { DP-1: wide }
      window-margin-size: 12
      rules-disabled: [float-small-dialogs]
  - name: evening
    priority: 10
    when:
      time: { days: [mon, fri], from: \"18:00\", to: \"23:30\" }
    set: { window-margin-size: 4 }
  - name: meeting
    when:
      focused-app: { field: app-id, pattern: \"zoom*\" }
      network: { ssid: \"Office*\" }
    set: { layouts: [maximized] }
";

#[test]
fn profiles_decode_in_declaration_order_without_diagnostics() {
    let (config, diagnostics) = TempConfig::with(PROFILES).load();
    assert_eq!(diagnostics, Vec::new());

    let (profiles, problems) = config.profiles();
    assert_eq!(problems, Vec::new());
    let names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["docked", "evening", "meeting"]);

    let docked = &profiles[0];
    assert_eq!(docked.priority, 20);
    assert_eq!(
        docked.when,
        [Condition::Outputs(OutputsCondition::ConnectedAll(vec![
            "DP-1".into(),
            "DP-2".into()
        ]))]
    );
    assert_eq!(
        docked.set.layouts,
        Some(vec!["wide".to_owned(), "tall".to_owned()])
    );
    assert_eq!(docked.set.output_layouts["DP-1"], "wide");
    assert_eq!(docked.set.window_margin_size, Some(12));
    assert_eq!(docked.set.rules_disabled, ["float-small-dialogs"]);

    let Condition::Time(time) = &profiles[1].when[0] else {
        panic!("evening is a time profile: {:?}", profiles[1].when);
    };
    assert_eq!(
        time.days.iter().copied().collect::<Vec<_>>(),
        [Weekday::Mon, Weekday::Fri]
    );
    assert_eq!(time.from.minute_of_day(), 18 * 60);
    assert_eq!(time.to.minute_of_day(), 23 * 60 + 30);

    let meeting = &profiles[2];
    assert_eq!(meeting.priority, 0);
    assert_eq!(
        meeting.when,
        [
            Condition::FocusedApp(RuleSelector::new(IdentityField::AppId, "zoom*")),
            Condition::Network(NetworkCondition::Ssid("Office*".into())),
        ]
    );
}

#[test]
fn an_unknown_overlay_key_drops_only_that_profile() {
    let yaml = "\
window-margin-size: 8
profiles:
  - name: broken
    when: { outputs: { count-at-least: 2 } }
    set: { shortcuts: { focus-left: [super, h] } }
  - name: kept
    when: { outputs: { count-at-most: 1 } }
    set: { window-max-count: 3 }
";
    let (config, diagnostics) = TempConfig::with(yaml).load();
    assert_eq!(config.window_margin_size, 8);

    let overlay_key: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.code == "error-profile-overlay-key")
        .collect();
    assert_eq!(overlay_key.len(), 1, "diagnostics: {diagnostics:?}");
    assert!(
        overlay_key[0]
            .args
            .contains(&("key", "shortcuts".to_owned())),
        "{overlay_key:?}"
    );
    assert!(
        overlay_key[0].args.contains(&("name", "broken".to_owned())),
        "{overlay_key:?}"
    );
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.code == "error-config-unsupported-key"),
        "profiles is a known key: {diagnostics:?}"
    );

    let (profiles, problems) = config.profiles();
    assert_eq!(problems.len(), 1);
    let names: Vec<&str> = profiles.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["kept"]);
    assert_eq!(profiles[0].set.window_max_count, Some(3));
}

#[test]
fn an_invalid_profile_is_named_in_its_diagnostic() {
    let yaml = "\
profiles:
  - name: no-conditions
    when: {}
    set: { window-margins: true }
  - name: out-of-range
    priority: 101
    when: { network: { interface: \"enp*\" } }
    set: { window-margin-size: 4 }
  - name: Bad_Name
    when: { network: { interface: \"enp*\" } }
    set: {}
  - name: late
    when: { time: { days: [sun], from: \"25:00\", to: \"26:00\" } }
    set: {}
";
    let (config, diagnostics) = TempConfig::with(yaml).load();
    let invalid: Vec<&str> = diagnostics
        .iter()
        .filter(|d| d.code == "error-profile-invalid")
        .filter_map(|d| d.args.iter().find(|(name, _)| *name == "name"))
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(
        invalid,
        ["no-conditions", "out-of-range", "Bad_Name", "late"]
    );
    assert_eq!(config.profiles().0, Vec::new());
}

#[test]
fn a_save_keeps_the_profiles_block_and_its_comments() {
    let file = TempConfig::with(PROFILES);
    let (mut config, _) = file.load();
    config.window_margin_size = 10;
    save_config(&file.path, &config).unwrap();

    assert_eq!(
        file.text(),
        PROFILES.replace("window-margin-size: 8\n", "window-margin-size: 10\n")
    );
}

#[test]
fn the_overlay_sits_between_the_file_and_the_overrides() {
    let (mut base, _) = TempConfig::with("window-margin-size: 8\nwindow-margins: false\n").load();
    base.floating = vec![FloatingBundle::new("float-small-dialogs")];
    let overlay = ProfileOverlay {
        layouts: Some(vec!["wide".into(), "no-such-layout".into()]),
        output_layouts: [("DP-1".to_owned(), "tall".to_owned())].into(),
        window_margins: Some(true),
        window_margin_size: Some(12),
        rules_disabled: vec!["float-small-dialogs".into()],
        ..ProfileOverlay::default()
    };

    let profiled = base.with_profile(&overlay);
    assert_eq!(profiled.window_margin_size, 12);
    assert!(profiled.window_margins);
    assert_eq!(profiled.layouts, [LayoutId::Wide]);
    assert_eq!(profiled.unknown_layouts, ["no-such-layout"]);
    assert_eq!(profiled.output_layouts()["DP-1"], LayoutId::Tall);
    assert!(!profiled.floating[0].enabled);
    assert_eq!(base.window_margin_size, 8, "the file value is untouched");
    assert!(base.floating[0].enabled);

    let mut effective = profiled;
    effective.apply_overrides(&ConfigOverrides {
        window_margin_size: Some(20),
        ..ConfigOverrides::default()
    });
    assert_eq!(effective.window_margin_size, 20);
    assert!(effective.window_margins);
}

#[test]
fn an_empty_overlay_changes_nothing() {
    let (base, _) = TempConfig::with(PROFILES).load();
    assert_eq!(base.with_profile(&ProfileOverlay::default()), base);
}

#[test]
fn the_saved_document_leaves_out_only_the_values_still_profiled() {
    let (mut file, _) = TempConfig::with(
        "layouts:\n  - tall\nwindow-margin-size: 8\nwindow-margins: false\nscreen-padding-top: 2\ntessera-output-layouts:\n  DP-1: wide\n",
    )
    .load();
    file.floating = vec![FloatingBundle::new("float-small-dialogs")];
    let overlay = ProfileOverlay {
        layouts: Some(vec!["monocle".into()]),
        output_layouts: [
            ("DP-1".to_owned(), "tall".to_owned()),
            ("HDMI-1".to_owned(), "grid".to_owned()),
        ]
        .into(),
        window_margins: Some(true),
        window_margin_size: Some(12),
        screen_padding_top: Some(30),
        rules_disabled: vec!["float-small-dialogs".into()],
        ..ProfileOverlay::default()
    };
    let mut running = file.with_profile(&overlay);
    // The user changes one profiled value during the profile: a choice of theirs.
    running.screen_padding_top = 5;

    let document = running.without_profile(&overlay, &file);

    assert_eq!(document.layouts, file.layouts);
    assert_eq!(document.window_margin_size, 8);
    assert!(!document.window_margins);
    assert_eq!(document.screen_padding_top, 5);
    assert_eq!(document.output_layouts(), file.output_layouts());
    assert!(document.floating[0].enabled);
    assert_eq!(document.extra, file.extra);
}

#[test]
fn without_a_profiled_change_the_document_is_the_file() {
    let (file, _) = TempConfig::with(PROFILES).load();
    let overlay = ProfileOverlay {
        window_margin_size: Some(3),
        layouts: Some(vec!["grid".into()]),
        ..ProfileOverlay::default()
    };
    assert_eq!(
        file.with_profile(&overlay).without_profile(&overlay, &file),
        file
    );
}

#[test]
fn every_profile_diagnostic_is_worded_in_every_locale() {
    let yaml = "\
profiles:
  - name: broken
    when: { outputs: { count-at-least: 2 } }
    set: { shortcuts: { focus-left: [super, h] } }
  - name: Bad_Name
    when: { network: \"enp*\" }
    set: { window-margin-size: 4 }
";
    let (_, diagnostics) = TempConfig::with(yaml).load();
    let codes: Vec<&str> = diagnostics.iter().map(|d| d.code.as_str()).collect();
    assert!(codes.contains(&"error-profile-overlay-key"), "{codes:?}");
    assert!(codes.contains(&"error-profile-invalid"), "{codes:?}");

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for diagnostic in &diagnostics {
            let text = diagnostic.text(&localizer);
            assert!(
                !text.trim().is_empty() && !text.contains(diagnostic.code.as_str()),
                "{locale}: {} is not worded: {text}",
                diagnostic.code
            );
            assert!(
                !text.contains('$'),
                "{locale}: unfilled placeholder: {text}"
            );
        }
        let overlay = diagnostics
            .iter()
            .find(|d| d.code == "error-profile-overlay-key")
            .expect("the overlay-key diagnostic");
        let text = overlay.text(&localizer);
        assert!(
            text.contains("broken") && text.contains("shortcuts"),
            "{locale}: the profile and the key are named: {text}"
        );
    }
}

#[test]
fn profile_edit_preserves_comments_handwritten_keys_invalid_neighbours_and_base() {
    use tessera_config::ProfileEdit;
    let source = PROFILES.replace("priority: 20","priority: 20 # keep desk").replace("rules-disabled:", "screen-padding-top: 1\n      screen-padding-right: 2\n      screen-padding-bottom: 3\n      screen-padding-left: 4\n      rules-disabled:");
    let file = TempConfig::with(&format!(
        "{source}  - name: future\n    future: [keep] # untouched\n"
    ));
    let (base, _) = file.load();
    let overlay = base.profiles().0[0].set.clone();
    let mut config = base.with_profile(&overlay);
    config
        .set_profiles(&ProfileEdit::Save {
            index: Some(0),
            fields: serde_json::json!({"name":"desk","set":{"window-margin-size":9}}),
        })
        .unwrap();
    let written = save_config(&file.path, &config.without_profile(&overlay, &base)).unwrap();
    assert!(
        written.contains("# keep desk") && written.contains("# untouched"),
        "{written}"
    );
    let (read, _) = file.load();
    let (profiles, errors) = read.profiles();
    assert_eq!(read.window_margin_size, 8);
    assert_eq!(profiles[0].set.window_margin_size, Some(9));
    assert_eq!(profiles[0].set.rules_disabled, overlay.rules_disabled);
    assert_eq!(profiles[0].set.screen_padding_left, Some(4));
    assert_eq!(errors.len(), 1);
    assert_eq!(read.profile_entries()[3]["future"][0], "keep");
}

#[test]
fn profiles_order_after_create_move_delete_and_reload() {
    use tessera_config::ProfileEdit;
    use tessera_core::profiles::*;
    for count in [10, 11, 120] {
        let file = TempConfig::with("");
        let (mut config, _) = file.load();
        for i in 0..=count {
            config.set_profiles(&ProfileEdit::Save{index:None,fields:serde_json::json!({"name":format!("p{i}"),"when":{"outputs":{"connected-all":["A"]}},"set":{"window-margin-size":7}})}).unwrap();
        }
        config
            .set_profiles(&ProfileEdit::Delete { index: 0 })
            .unwrap();
        config
            .set_profiles(&ProfileEdit::Move {
                from: count - 1,
                to: 0,
            })
            .unwrap();
        save_config(&file.path, &config).unwrap();
        let profiles = file.load().0.profiles().0;
        assert_eq!(profiles.len(), count);
        let rules: Vec<_> = profiles
            .iter()
            .map(|p| ProfileRule {
                name: &p.name,
                priority: p.priority,
                when: &p.when,
            })
            .collect();
        let facts = ContextFacts {
            outputs: Fact::Known(vec![ConnectedOutput {
                names: vec!["A".into()],
                connector: None,
            }]),
            local_time: Fact::Unknown(UnknownReason::Unsupported),
            focused_app: Fact::Known(None),
            network: Fact::Unknown(UnknownReason::Unsupported),
        };
        assert_eq!(
            select(
                &rules,
                &facts,
                &mut SelectionState::default(),
                std::time::Instant::now()
            )
            .candidate
            .unwrap()
            .as_str(),
            "p0"
        );
    }
}
