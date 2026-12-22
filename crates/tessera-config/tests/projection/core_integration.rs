// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration coverage for the YAML-to-pure-core configuration path.

use std::fs;

use crate::support::TempDir;

use tessera_config::{AppConfig, ConfigOverrides, load_config, save_config};
use tessera_core::CoreError;
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, Placement, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;
use tessera_core::rules::{FloatReason, should_float};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("non-empty rectangle")
}

fn window(id: u64, output: OutputId, class: &str) -> Window {
    let mut w = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
    w.observed.identity.class = class.into();
    w.observed.client = Some(rect(0, 0, 900, 700));
    w
}

fn state(config: &AppConfig, layout: LayoutId, windows: Vec<Window>) -> Session {
    let mut state = Session::default();
    state.windows = windows.into_iter().map(|w| (w.id(), w)).collect();
    let slot = state.layout_slot(None);
    tessera_core::commands::apply_command(
        &mut state,
        tessera_core::commands::Command::RestoreSlot {
            workspace: slot.workspace,
            output: slot.output,
            entry: tessera_core::model::SlotLayout {
                layout,
                choice: tessera_core::model::LayoutChoice::Native,
                options: config.layout_options(),
            },
        },
    )
    .unwrap();
    state.update_policy(|policy| {
        policy.window_frame_margins = config.window_frame_margins();
        policy.screen_padding.insets = config.screen_padding();
    });
    state
        .set_configured_layouts(config.layouts.clone())
        .expect("layouts present");
    state.set_work_area(OutputId::new(1), rect(0, 0, 1000, 800));
    state.set_work_area(OutputId::new(2), rect(1000, 0, 800, 600));
    state
}

trait TileOutputs {
    fn try_tile_outputs(&self) -> Result<Vec<(OutputId, Vec<Placement>)>, CoreError>;
}

impl TileOutputs for Session {
    fn try_tile_outputs(&self) -> Result<Vec<(OutputId, Vec<Placement>)>, CoreError> {
        self.tiled_outputs()
            .into_iter()
            .map(|output| Ok((output, self.placements_for_output(output)?)))
            .collect()
    }
}

fn placements_for(state: &Session, output: OutputId) -> Vec<Placement> {
    state
        .try_tile_outputs()
        .unwrap()
        .into_iter()
        .find(|(id, _)| *id == output)
        .unwrap()
        .1
}

#[test]
fn default_keys_flow_into_core_placements_on_two_outputs() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(
        &path,
        r#"layouts: [tall, wide, maximized, column]
window-margins: false
smart-window-margins: false
window-margin-size: 0
window-minimum-width: 0
window-minimum-height: 0
floating: []
floating-is-blacklist: true
float-small-windows: true
small-window-size: 500
screen-padding-top: 0
screen-padding-right: 0
screen-padding-bottom: 0
screen-padding-left: 0
"#,
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty());
    assert_eq!(
        config.layouts,
        [
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column
        ]
    );

    let output_a = OutputId::new(1);
    let output_b = OutputId::new(2);
    let app = state(
        &config,
        config.layouts[0],
        vec![
            window(1, output_a, "Editor"),
            window(2, output_a, "Browser"),
            window(3, output_b, "Terminal"),
        ],
    );
    assert_eq!(
        placements_for(&app, output_a),
        vec![
            Placement {
                window: WindowId::new(1),
                frame: rect(0, 0, 500, 800)
            },
            Placement {
                window: WindowId::new(2),
                frame: rect(500, 0, 500, 800)
            },
        ]
    );
    assert_eq!(
        placements_for(&app, output_b),
        vec![Placement {
            window: WindowId::new(3),
            frame: rect(1000, 0, 800, 600)
        },]
    );
}

#[test]
fn padding_and_enabled_window_margin_configuration_insets_exactly() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(
        &path,
        r#"layouts: [tall]
window-margins: true
window-margin-size: 7
screen-padding-top: 10
screen-padding-right: 20
screen-padding-bottom: 30
screen-padding-left: 40
"#,
    )
    .unwrap();
    let (config, _) = load_config(&path).unwrap();
    assert_eq!(config.window_margin_size, 7);
    let app = state(
        &config,
        LayoutId::Maximized,
        vec![
            window(1, OutputId::new(1), "A"),
            window(2, OutputId::new(1), "B"),
        ],
    );
    // Odd window-margin-size: the full 7px gap is kept at every screen edge
    // (area + frame insets sum to 7).
    assert_eq!(
        placements_for(&app, OutputId::new(1)),
        vec![
            Placement {
                window: WindowId::new(1),
                frame: rect(47, 17, 926, 746)
            },
            Placement {
                window: WindowId::new(2),
                frame: rect(47, 17, 926, 746)
            },
        ]
    );
}

#[test]
fn smart_maximized_margins_are_suppressed_but_config_projects_them() {
    let config = AppConfig {
        window_margins: true,
        smart_window_margins: true,
        window_margin_size: 7,
        screen_padding_top: 10,
        screen_padding_right: 20,
        screen_padding_bottom: 30,
        screen_padding_left: 40,
        ..Default::default()
    };
    assert_eq!(config.window_frame_margins().size, 7);
    assert!(config.window_frame_margins().enabled);
    assert!(config.window_frame_margins().smart);
    assert_eq!(config.layout_options().margins.left, 40);

    let app = state(
        &config,
        LayoutId::Maximized,
        vec![
            window(1, OutputId::new(1), "A"),
            window(2, OutputId::new(1), "B"),
        ],
    );
    assert_eq!(
        placements_for(&app, OutputId::new(1)),
        vec![
            Placement {
                window: WindowId::new(1),
                frame: rect(40, 10, 940, 760)
            },
            Placement {
                window: WindowId::new(2),
                frame: rect(40, 10, 940, 760)
            },
        ]
    );
}

#[test]
fn floating_rules_filter_windows_before_tiling_and_honor_polarity() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(&path, "layouts: [tall]\nfloating: [DialogApp]\nfloating-is-blacklist: true\nfloat-small-windows: false\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let output = OutputId::new(1);
    let mut matched = window(1, output, "DialogApp");
    let mut unmatched = window(2, output, "Editor");
    let cases = [
        (true, "DialogApp", FloatReason::ConfiguredFloating),
        (true, "Editor", FloatReason::NotFloating),
        (false, "DialogApp", FloatReason::NotConfiguredFloating),
        (false, "Editor", FloatReason::ConfiguredFloating),
    ];
    for (blacklist, class, expected) in cases {
        config.floating_is_blacklist = blacklist;
        let candidate = if class == "DialogApp" {
            &matched
        } else {
            &unmatched
        };
        let reason = should_float(candidate, &config.rule_set());
        assert_eq!(reason, expected, "blacklist={blacklist}, class={class}");
        if class == "DialogApp" {
            matched.model.set_rule_float(reason);
            unmatched
                .model
                .set_rule_float(should_float(&unmatched, &config.rule_set()));
        } else {
            unmatched.model.set_rule_float(reason);
            matched
                .model
                .set_rule_float(should_float(&matched, &config.rule_set()));
        }
        let app = state(
            &config,
            LayoutId::Tall,
            vec![matched.clone(), unmatched.clone()],
        );
        let actual: Vec<_> = placements_for(&app, output)
            .into_iter()
            .map(|p| p.window)
            .collect();
        let expected_ids: Vec<_> = [&matched, &unmatched]
            .into_iter()
            .filter(|w| w.placement().is_tiled())
            .map(|w| w.id())
            .collect();
        assert_eq!(
            actual, expected_ids,
            "caller filter: blacklist={blacklist}, class={class}"
        );
        matched
            .model
            .set_rule_float(tessera_core::rules::FloatReason::NotFloating);
        unmatched
            .model
            .set_rule_float(tessera_core::rules::FloatReason::NotFloating);
    }
}

#[test]
fn unknown_layouts_are_diagnosed_preserved_and_ordered_after_decoded() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(&path, "layouts: [wide, midnight-special, tall]\n").unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.iter().any(
        |diagnostic| diagnostic.code == "error-config-unknown-layout"
            && diagnostic.detail == "midnight-special"
    ));
    assert_eq!(config.layout_keys(), ["wide", "tall", "midnight-special"]);
    save_config(&path, &config).unwrap();
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("midnight-special")
    );
}

#[test]
fn load_save_load_preserves_config_and_geometry() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(&path, "layouts: [tall, midnight-special]\nscreen-padding-left: 5\nscreen-padding-top: 9\nfuture-setting: {enabled: true}\n").unwrap();
    let (first, _) = load_config(&path).unwrap();
    let before = state(
        &first,
        first.layouts[0],
        vec![
            window(1, OutputId::new(1), "Editor"),
            window(2, OutputId::new(1), "Browser"),
        ],
    )
    .try_tile_outputs()
    .unwrap();
    save_config(&path, &first).unwrap();
    let (second, _) = load_config(&path).unwrap();
    let after = state(
        &second,
        second.layouts[0],
        vec![
            window(1, OutputId::new(1), "Editor"),
            window(2, OutputId::new(1), "Browser"),
        ],
    )
    .try_tile_outputs()
    .unwrap();
    assert_eq!(first, second);
    assert_eq!(before, after);
}

#[test]
fn overrides_change_live_tiling_without_mutating_disk_until_save() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(
        &path,
        "layouts: [maximized]\nwindow-margins: false\nsmart-window-margins: false\n",
    )
    .unwrap();
    let original = fs::read(&path).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    config.apply_overrides(&ConfigOverrides {
        window_margins: Some(true),
        window_margin_size: Some(7),
        ..ConfigOverrides::default()
    });
    let app = state(
        &config,
        config.layouts[0],
        vec![window(1, OutputId::new(1), "Editor")],
    );
    assert_eq!(
        placements_for(&app, OutputId::new(1)),
        vec![Placement {
            window: WindowId::new(1),
            frame: rect(7, 7, 986, 786)
        }]
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    save_config(&path, &config).unwrap();
    assert_ne!(fs::read(&path).unwrap(), original);
}

#[test]
fn empty_configuration_uses_default_layout_cycle_and_tiles_in_bounds() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(&path, "# empty configuration\n").unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty());
    assert_eq!(
        config.layouts,
        [
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column
        ]
    );
    let output = OutputId::new(1);
    let app = state(
        &config,
        config.layouts[0],
        vec![window(1, output, "A"), window(2, output, "B")],
    );
    let area = app.output_work_area(output).unwrap();
    let placements = placements_for(&app, output);
    assert_eq!(
        placements,
        vec![
            Placement {
                window: WindowId::new(1),
                frame: rect(0, 0, 500, 800)
            },
            Placement {
                window: WindowId::new(2),
                frame: rect(500, 0, 500, 800)
            }
        ]
    );
    assert!(
        placements
            .iter()
            .all(|placement| area.intersection(placement.frame) == Some(placement.frame))
    );
}

#[test]
fn floating_rules_with_window_titles_filter_specific_windows() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(
        &path,
        r#"
floating:
  - id: com.example.app
    window-titles:
      - Preferences
      - Inspector
"#,
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty());
    let rules = config.rule_set();

    let mut win1 = window(1, OutputId::new(1), "com.example.app");
    win1.model
        .set_rule_float(tessera_core::rules::should_float_with_title(
            &win1,
            &rules,
            Some("Preferences"),
        ));

    let mut win2 = window(2, OutputId::new(1), "com.example.app");
    win2.model
        .set_rule_float(tessera_core::rules::should_float_with_title(
            &win2,
            &rules,
            Some("Inspector - Elements"),
        ));

    let mut win3 = window(3, OutputId::new(1), "com.example.app");
    win3.model
        .set_rule_float(tessera_core::rules::should_float_with_title(
            &win3,
            &rules,
            Some("Main Window"),
        ));

    assert!(win1.is_floating(), "Preferences title must float");
    assert!(
        win2.is_floating(),
        "Inspector regex title must float unanchored"
    );
    assert!(!win3.is_floating(), "Main Window title must stay tiled");
}

#[test]
fn the_applications_own_windows_float_out_of_the_box() {
    let rules = AppConfig::default().rule_set();

    let preferences = window(1, OutputId::new(1), "tessera");
    assert_eq!(
        should_float(&preferences, &rules),
        FloatReason::ConfiguredFloating,
        "the preferences window floats without a configured rule"
    );

    let preview = window(2, OutputId::new(1), "preferences_preview");
    assert_eq!(
        should_float(&preview, &rules),
        FloatReason::ConfiguredFloating,
        "the preferences preview tool floats without a configured rule"
    );
}

#[test]
fn legacy_glob_window_titles_produce_migration_diagnostics_and_preserve_yaml_data() {
    let temp = TempDir::new("core-integration");
    let source_path = temp.join("config.yml");
    let target_path = temp.join("saved.yml");
    fs::write(
        &source_path,
        r#"
floating:
  - id: org.example.app
    window-titles:
      - "*Dialog"
      - "Settings*"
"#,
    )
    .unwrap();

    let (config, diagnostics) = load_config(&source_path).expect("load config");
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0].code, "error-config-legacy-glob-window-title");
    assert_eq!(
        diagnostics[0].field.as_deref(),
        Some("floating[0].window-titles[0]")
    );
    assert_eq!(diagnostics[0].detail, "*Dialog");

    assert_eq!(diagnostics[1].code, "error-config-legacy-glob-window-title");
    assert_eq!(
        diagnostics[1].field.as_deref(),
        Some("floating[0].window-titles[1]")
    );
    assert_eq!(diagnostics[1].detail, "Settings*");

    // The data is preserved in config.floating, not converted or dropped.
    assert_eq!(
        config.floating[0].window_titles,
        vec!["*Dialog".to_string(), "Settings*".to_string()]
    );

    // Saving preserves the data into the YAML file.
    tessera_config::save_config(&target_path, &config).expect("save config");
    let (reloaded_config, reloaded_diagnostics) =
        load_config(&target_path).expect("reload saved config");
    assert_eq!(
        reloaded_config.floating[0].window_titles,
        vec!["*Dialog".to_string(), "Settings*".to_string()]
    );
    assert_eq!(reloaded_diagnostics.len(), 2);

    // Diagnostics are localizable in both en and pt-BR.
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        for d in &diagnostics {
            let text = d.text(&localizer);
            assert_ne!(
                text, d.code,
                "missing translation for {} in {}",
                d.code, locale
            );
        }
    }
}

#[test]
fn invalid_regex_window_titles_produce_diagnostics_without_silencing() {
    let temp = TempDir::new("core-integration");
    let path = temp.join("config.yml");
    fs::write(
        &path,
        r#"
floating:
  - id: org.example.app
    window-titles:
      - "(unclosed"
      - "[a-z"
"#,
    )
    .unwrap();

    let (config, diagnostics) = load_config(&path).expect("load config");
    assert_eq!(diagnostics.len(), 2);
    assert_eq!(diagnostics[0].code, "error-config-invalid-regex");
    assert_eq!(
        diagnostics[0].field.as_deref(),
        Some("floating[0].window-titles[0]")
    );
    assert_eq!(diagnostics[0].detail, "(unclosed");

    assert_eq!(diagnostics[1].code, "error-config-invalid-regex");
    assert_eq!(
        diagnostics[1].field.as_deref(),
        Some("floating[0].window-titles[1]")
    );
    assert_eq!(diagnostics[1].detail, "[a-z");

    // Data is preserved in config.
    assert_eq!(
        config.floating[0].window_titles,
        vec!["(unclosed".to_string(), "[a-z".to_string()]
    );

    // Diagnostics are localizable in both en and pt-BR.
    for locale in tessera_i18n::shipped_locales() {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        for d in &diagnostics {
            let text = d.text(&localizer);
            assert_ne!(
                text, d.code,
                "missing translation for {} in {}",
                d.code, locale
            );
        }
    }
}
