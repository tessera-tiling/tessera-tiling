// SPDX-License-Identifier: GPL-3.0-or-later
//! Window titles that carry backslashes, colons, pipes and other YAML-significant
//! characters must survive `save_config` -> `load_config` byte for byte, in
//! floating rules and in workspace assignments.
use tessera_config::{AppConfig, RawValue, WINDOW_WORKSPACES_KEY, load_config, save_config};
use tessera_core::rules::WorkspaceRule;
use tessera_settings::FloatingBundle;

fn titles() -> Vec<String> {
    [
        r"a\:b",
        r"a\\b",
        r"a\|b",
        r"\:\\\|",
        r"trailing\",
        "a:b",
        "key: value",
        "a #b",
        "# leading hash",
        r#"say "hi""#,
        "it's",
        "título 日本語 ✓",
        r"C:\\Program Files\\x",
        r"C:\Program Files\x",
        "- dash",
        "[bracket]",
        "{brace}",
        "a|b;c,d",
        " padded ",
        "&anchor",
        "*alias",
        "!tag",
        "@at",
        "%percent",
        "? q",
        "true",
        "null",
        "123",
    ]
    .map(String::from)
    .to_vec()
}

fn config_with(titles: &[String]) -> AppConfig {
    let mut config = AppConfig {
        floating: vec![FloatingBundle {
            bundle_id: r"C:\\Program Files\\app".into(),
            window_titles: titles.to_vec(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }],
        ..AppConfig::default()
    };
    let rules = [WorkspaceRule {
        id: r"a\:b|c".into(),
        window_titles: titles.to_vec(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(3),
        ),
        scope: None,
        enabled: true,
    }];
    assert!(config.set_window_workspaces(&rules));
    config
}

#[test]
fn escaped_titles_round_trip_through_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let titles = titles();
    save_config(&path, &config_with(&titles)).unwrap();

    let (loaded, _) = load_config(&path).unwrap();
    assert_eq!(loaded.floating[0].bundle_id, r"C:\\Program Files\\app");
    assert_eq!(loaded.floating[0].window_titles, titles);
    let rules = loaded.window_workspaces();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].id, r"a\:b|c");
    assert_eq!(rules[0].window_titles, titles);
    assert_eq!(
        rules[0].destination.workspace,
        tessera_core::rules::DestinationWorkspace::Named(tessera_core::model::WorkspaceId::new(3))
    );

    // A second save of the loaded config is a fixed point.
    let first = std::fs::read_to_string(&path).unwrap();
    save_config(&path, &loaded).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
}

#[test]
fn each_title_round_trips_on_its_own() {
    let dir = tempfile::tempdir().unwrap();
    for title in titles() {
        let path = dir.path().join("tessera.yml");
        let _ = std::fs::remove_file(&path);
        save_config(&path, &config_with(std::slice::from_ref(&title))).unwrap();
        let (loaded, _) = load_config(&path).unwrap();
        assert_eq!(
            loaded.floating[0].window_titles,
            std::slice::from_ref(&title),
            "{title:?}"
        );
        assert_eq!(
            loaded.window_workspaces()[0].window_titles,
            std::slice::from_ref(&title),
            "{title:?}"
        );
    }
}

/// Hand-written YAML keeps its backslashes literally: single quotes do not
/// process escapes, and the saved file reads back to the same raw values.
#[test]
fn hand_written_single_quoted_escapes_load_literally_and_survive_a_resave() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.yml");
    let target = dir.path().join("target.yml");
    std::fs::write(
        &source,
        concat!(
            "floating:\n",
            "  - id: app\n",
            "    window-titles: ['a\\:b', 'a\\\\b', 'a\\|b', 'C:\\Program Files\\x']\n",
            "workspace-assignments:\n",
            "  - id: app\n",
            "    window-titles: ['a\\:b', 'a\\\\b', 'a\\|b']\n",
            "    workspace: 1\n",
        ),
    )
    .unwrap();
    let (loaded, _) = load_config(&source).unwrap();
    assert_eq!(
        loaded.floating[0].window_titles,
        [r"a\:b", r"a\\b", r"a\|b", r"C:\Program Files\x"]
    );
    assert_eq!(
        loaded.window_workspaces()[0].window_titles,
        [r"a\:b", r"a\\b", r"a\|b"]
    );

    save_config(&target, &loaded).unwrap();
    let raw = |path: &std::path::Path| -> std::collections::BTreeMap<String, RawValue> {
        serde_saphyr::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let (before, after) = (raw(&source), raw(&target));
    assert_eq!(before["floating"], after["floating"]);
    assert_eq!(before[WINDOW_WORKSPACES_KEY], after[WINDOW_WORKSPACES_KEY]);
}
