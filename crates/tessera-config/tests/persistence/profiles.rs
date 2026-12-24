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

mod comments_and_repairs {
    use super::save_config;
    use serde_json::json;
    use tessera_config::ProfileEdit;

    const THREE: &str = "\
profiles:
  # OFFICE: two monitors on the desk
  - name: office # office tail
    priority: 30
    when: { outputs: { connected-all: [DP-1] } }
    set: { window-margin-size: 1 }
  # TRAIN: laptop only
  - name: train # train tail
    priority: 20
    when: { outputs: { connected-all: [DP-2] } }
    set: { window-margin-size: 2 } # train gap
  # HOME: the big screen
  - name: home # home tail
    priority: 10
    when: { outputs: { connected-all: [DP-3] } }
    set: { window-margin-size: 3 }
";

    /// Each profile's own comments are the ones between its marker line and the next marker.
    fn owner(text: &str) -> Vec<(String, String)> {
        let lines: Vec<&str> = text.lines().collect();
        let mut out = vec![];
        for (i, l) in lines.iter().enumerate() {
            if let Some(c) = l.trim().strip_prefix("# ") {
                let word = c.split(':').next().unwrap().to_lowercase();
                let next = lines[i..].iter().find_map(|l| {
                    let l = l.trim().trim_start_matches("- ");
                    l.strip_prefix("name: ")
                        .map(|n| n.split(" #").next().unwrap().trim().to_owned())
                });
                out.push((word, next.unwrap_or_else(|| "nothing".into())));
            } else if let Some((head, tail)) = l
                .split_once("name: ")
                .and_then(|(_, r)| r.split_once(" # "))
            {
                out.push((tail.replace(" tail", ""), head.trim().to_owned()));
            }
        }
        out
    }
    /// The comment above a deleted profile stays in the file, as above any removed entry.
    fn check(what: &str, before: &str, edit: ProfileEdit, gone: &str) {
        let saved = super::super::saved_by_a_session(before, |c| {
            c.set_profiles(&edit).unwrap();
        });
        let text = saved.text();
        for (comment, profile) in owner(&text).into_iter().filter(|(c, _)| c != gone) {
            assert_eq!(
                comment, profile,
                "{what}: the comment of {comment} stands on {profile}\n{text}"
            );
        }
        for name in ["office", "train", "home"].iter().filter(|n| **n != gone) {
            assert!(
                text.contains(&format!("# {}:", name.to_uppercase())),
                "{what}: the comment of {name} is gone\n{text}"
            );
            assert!(
                text.contains(&format!("# {name} tail")),
                "{what}: the tail comment of {name} is gone\n{text}"
            );
        }
    }
    #[test]
    fn a_move_carries_the_comments_of_each_profile() {
        check("move", THREE, ProfileEdit::Move { from: 2, to: 0 }, "");
    }
    #[test]
    fn a_delete_leaves_the_comments_of_the_others() {
        check("delete", THREE, ProfileEdit::Delete { index: 1 }, "train");
    }
    #[test]
    fn a_delete_of_the_first_leaves_the_comments_of_the_others() {
        check(
            "delete first",
            THREE,
            ProfileEdit::Delete { index: 0 },
            "office",
        );
    }
    #[test]
    fn a_new_profile_keeps_the_comments_in_place() {
        // In the second text the new profile takes the priority that `office` had.
        let taken = THREE
            .replace("priority: 30", "priority: 40")
            .replace("priority: 20", "priority: 30")
            .replace("priority: 10", "priority: 20");
        for before in [THREE, &taken] {
            check(
                "new",
                before,
                ProfileEdit::Save {
                    index: None,
                    fields: json!({"name":"cafe","when":{"network":{"ssid":"x"}},"set":{"window-margin-size":7}}),
                },
                "",
            );
        }
    }
    #[test]
    fn a_rename_keeps_the_comments_in_place() {
        let saved = super::super::saved_by_a_session(THREE, |c| {
            c.set_profiles(&ProfileEdit::Save {
                index: Some(1),
                fields: json!({"name":"bus"}),
            })
            .unwrap();
        });
        assert_eq!(saved.text(), THREE.replace("name: train", "name: bus"));
    }

    /// Each edit starts from the bytes saved by the previous one. A removed
    /// profile leaves its leading note behind, but loses its inline comment.
    #[test]
    fn five_profile_edits_keep_the_surviving_lines_across_saves() {
        let save = |before: &str, edit: ProfileEdit, names: &[&str]| {
            let file = super::super::saved_by_a_session(before, |config| {
                config.set_profiles(&edit).unwrap();
            });
            let entries = file.reloaded().0.profile_entries();
            let actual: Vec<_> = entries
                .iter()
                .map(|e| e["name"].as_str().unwrap())
                .collect();
            assert_eq!(actual, names);
            let after = file.text();
            for note in [
                "# OFFICE: two monitors on the desk",
                "# TRAIN: laptop only",
                "# HOME: the big screen",
            ] {
                assert_eq!(after.matches(note).count(), 1, "{after}");
            }
            for name in ["home", "office"] {
                assert_eq!(
                    after.contains(&format!("# {name} tail")),
                    names.contains(&name),
                    "{after}"
                );
            }
            after
        };
        let moved = save(
            THREE,
            ProfileEdit::Move { from: 2, to: 0 },
            &["home", "office", "train"],
        );
        let deleted = save(&moved, ProfileEdit::Delete { index: 1 }, &["home", "train"]);
        let first = save(&deleted, ProfileEdit::Delete { index: 0 }, &["train"]);
        let added = save(
            &first,
            ProfileEdit::Save {
                index: None,
                fields: json!({"name":"cafe","when":{"network":{"ssid":"x"}},"set":{"window-margin-size":7}}),
            },
            &["cafe", "train"],
        );
        let train = THREE.find("  # TRAIN").unwrap();
        let home = THREE.find("  # HOME").unwrap();
        let block = THREE[train..home].replace("priority: 20", "priority: 10");
        for text in [&moved, &deleted, &first, &added] {
            assert!(text.contains(&block), "{text}");
        }
        let renamed = save(
            &added,
            ProfileEdit::Save {
                index: Some(1),
                fields: json!({"name":"bus"}),
            },
            &["cafe", "bus"],
        );
        assert_eq!(renamed, added.replace("name: train", "name: bus"));
    }

    #[test]
    fn an_empty_profiles_key_takes_a_first_profile() {
        for text in ["profiles:\n", "profiles: null\n", "profiles: []\n"] {
            let (mut c, d) = crate::support::TempConfig::with(text).load();
            let r = c.set_profiles(&ProfileEdit::Save { index: None, fields: json!({"name":"cafe","when":{"network":{"ssid":"x"}},"set":{"window-margin-size":7}}) });
            assert!(r.is_ok(), "{text:?}: {r:?}; diagnostics {d:?}");
            let saved = super::super::saved_by_a_session(text, |held| *held = c.clone());
            assert!(saved.text().contains("name: cafe"), "{}", saved.text());
        }
    }
    /// Moves the first entry to the end, because a repaired one takes the last rank.
    #[test]
    fn a_repaired_entry_keeps_its_unknown_fields_as_comments() {
        let text = "\
profiles:
  # OFFICE
  - name: office # tail
    future: # my plan
      - 1
      - two
    when:
      network: { ssid: x, bssid: aa }
    set:
      window-margn-size: 4 # typing error
      window-margin-size: 1
  # TRAIN
  - name: train
    when: { network: { ssid: z } }
    set: { window-margin-size: 2 }
";
        let edit = ProfileEdit::Save {
            index: Some(0),
            fields: json!({"when":{"network":{"ssid":"y"}},"set":{"window-margin-size":7}}),
        };
        let saved = super::super::saved_by_a_session(text, |c| {
            c.set_profiles(&edit).unwrap();
        });
        let text = saved.text();
        let load = |text: &str| crate::support::TempConfig::with(text).load().0;
        let (profiles, errors) = load(&text).profiles();
        assert_eq!((profiles.len(), errors.len()), (2, 0), "{text}");
        for own in [
            "  # OFFICE\n  # when:\n  #   network:\n  #     bssid: aa\n  - name: office # tail\n",
            "    # future: # my plan\n    #   - 1\n    #   - two\n",
            "      # window-margn-size: 4 # typing error\n",
        ] {
            assert!(text.contains(own), "{own}\n{text}");
        }
    }
    /// The name of the unknown field stands on the line of the dash.
    #[test]
    fn a_first_unknown_field_keeps_its_line_as_a_comment() {
        let text = "\
profiles:
  - plan: # mine
    - 1
    name: a
    when: { network: { ssid: x } }
    set: { window-margin-size: 1 }
";
        let edit = ProfileEdit::Save {
            index: Some(0),
            fields: json!({"set":{"window-margin-size":7}}),
        };
        let saved = super::super::saved_by_a_session(text, |c| {
            c.set_profiles(&edit).unwrap();
        });
        let text = saved.text();
        assert!(
            text.contains("  # plan: # mine\n  # - 1\n  - name: a\n"),
            "{text}"
        );
    }
    /// A list on one line has no place for the comment.
    #[test]
    fn a_save_that_would_lose_an_unknown_field_is_refused() {
        let text = "profiles: [{ name: a, future: 1, when: { network: { ssid: x } }, set: { window-margin-size: 1 } }]\n";
        let file = crate::support::TempConfig::with(text);
        let (mut config, _) = file.load();
        config
            .set_profiles(&ProfileEdit::Save {
                index: Some(0),
                fields: json!({"set":{"window-margin-size":7}}),
            })
            .unwrap();
        assert!(save_config(&file.path, &config).is_err());
        assert_eq!(std::fs::read_to_string(&file.path).unwrap(), text);
    }
}
