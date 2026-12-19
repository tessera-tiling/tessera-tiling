// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure logic behind the preference tabs (validation, pane models, rule fields, debug report,
//! catalog coverage): provider independent, so it runs on every CI leg. Moved from the
//! Linux-only GTK binary `preferences_tabs_ui`.

use std::collections::BTreeSet;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::{FloatingBundle, RemovedFloatingRule, Settings, WindowDecorations};
use tessera_ui::preferences::{DecorationsSupport, FloatingPaneModel, preference_control_id};
use tessera_ui::preferences::{SessionTerms, StatusIconPlace};
use tessera_ui::{
    AdjustmentDestination, Margins, PreferencesChange, PreferencesModel, SectionId, ShortcutAction,
    build_search_index, describe_shortcuts, floating_rule_fields, parse_bounded, parse_resize_step,
    parse_shortcut, uniform_margins, uniform_padding,
};

#[test]
fn test_parse_bounded_accepts_only_whole_numbers_in_range() {
    assert_eq!(parse_bounded("0", (0, 10)), Some(0));
    assert_eq!(parse_bounded(" 10 ", (0, 10)), Some(10));
    assert_eq!(parse_bounded("11", (0, 10)), None);
    assert_eq!(parse_bounded("", (0, 10)), None);
    assert_eq!(parse_bounded("-1", (0, 10)), None);
    assert_eq!(parse_bounded("+1", (0, 10)), None);
    assert_eq!(parse_bounded("1.5", (0, 10)), None);
    assert_eq!(parse_bounded("1 0", (0, 10)), None);
    assert_eq!(parse_bounded("99999999999999999999", (0, u32::MAX)), None);
    assert_eq!(parse_bounded("1", (2, 10)), None);
}

#[test]
fn test_uniform_margins_follow_the_switch() {
    assert_eq!(
        uniform_margins(true, 12),
        Margins {
            top: 12,
            right: 12,
            bottom: 12,
            left: 12
        }
    );
    assert_eq!(uniform_margins(false, 12), Margins::default());
}

#[test]
fn test_padding_is_saved_only_when_all_sides_agree() {
    let even = Margins {
        top: 8,
        right: 8,
        bottom: 8,
        left: 8,
    };
    assert_eq!(uniform_padding(even), Some(8));
    assert_eq!(uniform_padding(Margins::default()), Some(0));
    assert_eq!(uniform_padding(Margins { left: 9, ..even }), None);
    assert_eq!(uniform_padding(Margins { top: 9, ..even }), None);
}

#[test]
fn zero_margin_does_not_fall_back_to_stale_session_value() {
    let localizer = Localizer::with_locale("en");
    let config = Settings {
        window_margins: false,
        window_margin_size: 0,
        ..Settings::default()
    };
    let model = PreferencesModel::from_config(config, &localizer);

    assert_eq!(
        (
            model.general.window_margins,
            model.general.window_margin_size
        ),
        (false, 0)
    );
}

#[test]
fn test_pane_model_reflects_config_values() {
    let localizer = Localizer::with_locale("en");

    // Config-style model: the pane data wins.
    let config = Settings {
        window_margins: true,
        window_margin_size: 9,
        screen_padding_top: 3,
        screen_padding_right: 4,
        screen_padding_bottom: 5,
        screen_padding_left: 6,
        float_small_windows: false,
        small_window_size: 410,
        floating: vec![FloatingBundle {
            enabled: true,
            bundle_id: "org.gimp.GIMP".into(),
            window_titles: vec!["Toolbox".into()],
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }],
        ..Settings::default()
    };
    let model = PreferencesModel::from_config(config, &localizer);

    assert_eq!(
        (
            model.general.window_margins,
            model.general.window_margin_size
        ),
        (true, 9)
    );
    assert_eq!(
        model.general.screen_padding,
        Margins {
            top: 3,
            right: 4,
            bottom: 5,
            left: 6
        }
    );
    // A switched-off small-window rule remembers its size.
    assert_eq!(
        (
            model.floating.float_small_windows,
            model.floating.small_window_threshold
        ),
        (false, 410)
    );
    assert_eq!(model.floating.window_titles, ["Toolbox"]);
}

#[test]
fn test_floating_rule_fields_serialize_the_application_table() {
    let mut floating = FloatingPaneModel::new();
    floating.add_application("org.xfce.terminal");
    floating.add_application("org.mozilla.firefox");
    floating
        .set_rule_titles(0, vec!["Preferences".into()])
        .expect("rule exists");

    let on = floating_rule_fields(&floating, (true, 480));
    assert_eq!(on.float_rules, "org.xfce.terminal, org.mozilla.firefox");
    assert!(on.include_rules.is_empty() && on.exclude_rules.is_empty());
    assert_eq!(on.small_window_threshold, Some(480));

    // Switching the rule off keeps the application table without a threshold.
    let off = floating_rule_fields(&floating, (false, 480));
    assert_eq!(off.small_window_threshold, None);
    assert_eq!(off.float_rules, on.float_rules);

    // Removing the last application empties the list.
    floating.remove_application(0);
    floating.remove_application(0);
    assert!(
        floating_rule_fields(&floating, (false, 500))
            .float_rules
            .is_empty()
    );
    assert_eq!(floating.selected_app_index, None);
    assert!(floating.window_titles.is_empty());
}

#[test]
fn test_floating_titles_follow_the_selected_application() {
    let mut floating = FloatingPaneModel::new();
    floating.add_application("a");
    floating
        .set_rule_titles(0, vec!["one".into()])
        .expect("rule exists");
    floating.add_application("b");
    floating.select_app(1);
    assert!(floating.window_titles.is_empty());
    floating
        .set_rule_titles(1, vec!["two".into()])
        .expect("rule exists");
    assert_eq!(floating.window_titles, ["two"]);

    // Editing the unselected rule leaves the right-hand table alone.
    floating
        .set_rule_titles(0, vec!["one".into(), "uno".into()])
        .expect("rule exists");
    assert_eq!(floating.window_titles, ["two"]);

    floating.select_app(0);
    assert_eq!(floating.window_titles, ["one", "uno"]);
    floating
        .set_rule_titles(0, vec![])
        .expect("clearing a rule is allowed");
    assert!(floating.window_titles.is_empty());

    // Blank titles and unknown rules are refused without touching the model.
    assert!(floating.set_rule_titles(1, vec!["  ".into()]).is_none());
    assert!(floating.set_rule_titles(2, vec!["x".into()]).is_none());
    assert_eq!(floating.applications[1].window_titles, ["two"]);

    // An out-of-range selection clears the right-hand table.
    floating.select_app(usize::MAX);
    assert_eq!(floating.selected_app_index, None);
    assert!(floating.window_titles.is_empty());
}

#[test]
fn test_floating_rule_removal_and_restore_share_the_applications_control() {
    let remove_id = preference_control_id(
        &PreferencesChange::RemoveFloatingRule { index: 0 },
        Default::default(),
    );
    let restore_id = preference_control_id(
        &PreferencesChange::RestoreFloatingRule {
            removed: RemovedFloatingRule {
                bundle: FloatingBundle {
                    bundle_id: "test".into(),
                    window_titles: vec!["title".into()],
                    enabled: true,
                    open_in_main: false,
                    sticky: false,
                    open_fullscreen: false,
                    float_placement: None,
                },
                template: None,
                index: 0,
            },
        },
        Default::default(),
    );
    assert_eq!(remove_id, tessera_i18n::ids::UI_LABEL_FLOATING_APPLICATIONS);
    assert_eq!(restore_id, remove_id);
}

#[test]
fn test_mouse_and_shortcuts_change_control_ids_are_distinct() {
    let mut ids: Vec<&str> = [
        PreferencesChange::SetMouseFollowsFocus(true),
        PreferencesChange::SetFocusFollowsMouse(true),
        PreferencesChange::SetMouseSwapsWindows(true),
        PreferencesChange::SetMouseResizesWindows(true),
    ]
    .iter()
    .map(|change| preference_control_id(change, Default::default()).as_str())
    .collect();
    ids.extend(ShortcutAction::ALL.map(|action| {
        preference_control_id(
            &PreferencesChange::SetShortcut {
                shortcut: action,
                accelerator: "<Alt>space".into(),
            },
            Default::default(),
        )
        .as_str()
    }));
    assert!(ids.iter().all(|id| !id.is_empty()));
    let distinct: BTreeSet<_> = ids.iter().collect();
    assert_eq!(
        distinct.len(),
        ids.len(),
        "every control names its own message"
    );
}

#[test]
fn test_shortcut_rows_are_editable_and_saved_in_configuration() {
    let localizer = Localizer::with_locale("en");
    let rows = describe_shortcuts(&localizer);
    assert_eq!(rows.len(), ShortcutAction::ALL.len());

    for row in &rows {
        assert_eq!(
            row.destination,
            AdjustmentDestination::SavedInConfiguration,
            "{}: an accepted shortcut is persisted",
            row.key
        );
        assert!(
            row.unavailable_reason.is_empty(),
            "{}: an editable row has no blocking reason",
            row.key
        );
        if !row.accelerator.is_empty() {
            assert_eq!(
                parse_shortcut(
                    &row.accelerator,
                    tessera_core::actions::chord::PrimaryModifier::Control
                ),
                Ok(row.accelerator.clone()),
                "{}: the listed label is a valid GTK accelerator",
                row.key
            );
        }
    }
}

#[test]
fn test_pasted_shortcut_accelerators_are_normalized_on_edit() {
    assert_eq!(
        parse_shortcut(
            "  <Control><Alt>Return  ",
            tessera_core::actions::chord::PrimaryModifier::Control
        ),
        Ok("<Control><Alt>Return".into())
    );
    assert_eq!(
        parse_shortcut(
            "<Alt>space",
            tessera_core::actions::chord::PrimaryModifier::Control
        ),
        Ok("<Alt>space".into())
    );
    assert!(
        parse_shortcut(
            "Control+Alt+Return",
            tessera_core::actions::chord::PrimaryModifier::Control
        )
        .is_err()
    );
    assert!(
        parse_shortcut(
            "<Control><Alt>",
            tessera_core::actions::chord::PrimaryModifier::Control
        )
        .is_err()
    );
}

#[test]
fn test_parse_resize_step_accepts_percentages_and_keeps_fractions() {
    assert_eq!(parse_resize_step("1"), Some(1.0));
    assert_eq!(parse_resize_step(" 5 "), Some(5.0));
    assert_eq!(parse_resize_step("2.5"), Some(2.5));
    assert_eq!(parse_resize_step("100"), Some(100.0));
    assert_eq!(parse_resize_step("100.0"), Some(100.0));

    for rejected in [
        "", "0", "0.99", "100.1", "101", "-5", "+5", "5.", ".5", "1e1", "nan", "inf", "1 0", "5,5",
        "abc",
    ] {
        assert_eq!(parse_resize_step(rejected), None, "accepted {rejected:?}");
    }
}

#[test]
fn test_missing_upstream_general_and_layouts_controls_reflect_the_config() {
    let localizer = Localizer::with_locale("en");
    let mut config = Settings::default();
    let mut prefs = config.preferences.clone();
    prefs.ignore_menu_bar = true;
    prefs.window_resize_step = 7.5;
    prefs.restore_layouts_on_launch = false;
    config.preferences = prefs;

    let model = PreferencesModel::from_config(config, &localizer);
    assert!(model.general.ignore_menu_bar);
    assert_eq!(model.layouts.window_resize_step, 7.5);
    assert!(!model.general.restore_layouts_on_launch);

    // The placeholder model starts from the shipped default values.
    let placeholder = PreferencesModel::new(&localizer);
    assert!(!placeholder.general.ignore_menu_bar);
    assert_eq!(placeholder.layouts.window_resize_step, 5.0);
}

#[test]
fn test_missing_upstream_controls_have_their_change_ids() {
    let changes = [
        (
            PreferencesChange::SetIgnoreMenuBar(true),
            "ui-label-ignore-menu-bar",
        ),
        (
            PreferencesChange::SetWindowResizeStep(2.5),
            "ui-label-window-resize-interval",
        ),
        (
            PreferencesChange::OpenCustomLayoutsFolder,
            "ui-label-open-custom-layouts-folder",
        ),
    ];

    for (change, expected) in &changes {
        assert_eq!(
            preference_control_id(change, Default::default()).as_str(),
            *expected
        );
    }
}

/// The icon switch is worded after the menu bar where the icon lives there, the tray elsewhere.
#[test]
fn the_icon_change_names_the_control_the_platform_calls_it() {
    let change = PreferencesChange::SetHideMenuBarIcon(true);
    assert_eq!(
        preference_control_id(
            &change,
            SessionTerms {
                status_icon: StatusIconPlace::MenuBar,
                ..SessionTerms::default()
            }
        ),
        tessera_i18n::ids::UI_LABEL_SHOW_MENUBAR_ICON
    );
    assert_eq!(
        preference_control_id(&change, SessionTerms::default()),
        tessera_i18n::ids::UI_LABEL_SHOW_TRAY_ICON
    );
}

#[test]
fn test_missing_upstream_controls_are_searchable_in_their_upstream_section() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let index = build_search_index(&localizer);
        let anchor_in = |section: SectionId, anchor: &str| {
            index
                .entries_for(section)
                .iter()
                .any(|entry| entry.anchor == anchor)
        };

        assert!(anchor_in(SectionId::Spacing, "spacing.ignore-menu-bar"));
        assert!(anchor_in(SectionId::Layouts, "layouts.resize-interval"));
        assert!(anchor_in(SectionId::Layouts, "general.restore-layouts"));
        assert!(anchor_in(
            SectionId::Layouts,
            "layouts.custom-layouts-folder"
        ));
        // Restore-on-launch moved to Layouts.
        assert!(!anchor_in(SectionId::Spacing, "general.restore-layouts"));
    }
}

#[test]
fn window_decorations_change_names_its_control_and_defaults_to_keep() {
    assert_eq!(
        preference_control_id(
            &PreferencesChange::SetWindowDecorations(WindowDecorations::HideTiled),
            Default::default()
        ),
        tessera_i18n::ids::UI_LABEL_WINDOW_DECORATIONS
    );
    let model = PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
    assert_eq!(model.general.window_decorations, WindowDecorations::Keep);
    assert_eq!(
        model.general.decorations_support,
        DecorationsSupport::Unsupported,
        "no session was asked: the choice is not offered"
    );
}
