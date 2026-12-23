// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::{FloatingBundle, Settings};
use tessera_ui::preferences::edit::{Edit, change_for};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

#[test]
fn config_snapshot_includes_hud_mouse_and_debug_preferences() {
    let localizer = Localizer::with_locale("en");
    let mut config = Settings::default();
    let mut preferences = config.preferences.clone();
    preferences.enables_layout_hud = false;
    preferences.enables_layout_hud_on_space_change = false;
    preferences.enables_window_count_hud = false;
    preferences.mouse_follows_focus = false;
    preferences.focus_follows_mouse = true;
    preferences.mouse_swaps_windows = true;
    preferences.mouse_resizes_windows = true;
    preferences.debug_layout_info = true;
    config.preferences = preferences;

    let model = PreferencesModel::from_config(config, &localizer);

    assert!(!model.general.hud.enables_layout_hud);
    assert!(!model.general.hud.enables_layout_hud_on_space_change);
    assert!(!model.general.hud.enables_window_count_hud);
    assert!(!model.mouse.mouse_follows_focus);
    assert!(model.mouse.focus_follows_mouse);
    assert!(model.mouse.mouse_swaps_windows);
    assert!(model.mouse.mouse_resizes_windows);
    assert!(model.debug.debug_layout_info);
}

#[test]
fn test_floating_pane_dual_table_behavior() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);

    model.floating.add_application("org.xfce.terminal");
    assert_eq!(model.floating.applications.len(), 1);
    assert_eq!(model.floating.selected_app_index, Some(0));

    model
        .floating
        .set_rule_titles(0, vec!["Preferences".into()])
        .expect("rule exists");
    assert_eq!(model.floating.window_titles, vec!["Preferences"]);

    model.floating.add_application("org.mozilla.firefox");
    assert_eq!(model.floating.applications.len(), 2);

    model.floating.select_app(1);
    assert_eq!(model.floating.selected_app_index, Some(1));
    assert!(model.floating.window_titles.is_empty());

    model
        .floating
        .set_rule_titles(1, vec!["Picture-in-Picture".into()])
        .expect("rule exists");
    assert_eq!(model.floating.window_titles, vec!["Picture-in-Picture"]);

    model.floating.select_app(0);
    assert_eq!(model.floating.window_titles, vec!["Preferences"]);
}

#[test]
fn from_config_maps_every_pane_field() {
    let localizer = Localizer::with_locale("en");

    let original = Settings {
        layouts: vec![LayoutId::TwoPane, LayoutId::Bsp, LayoutId::Maximized],
        window_margins: true,
        smart_window_margins: true,
        window_margin_size: 14,
        window_minimum_width: 200,
        window_minimum_height: 150,
        floating: vec![
            FloatingBundle {
                enabled: true,
                bundle_id: "com.apple.calculator".to_string(),
                window_titles: vec!["Calculator".to_string()],
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            FloatingBundle {
                enabled: true,
                bundle_id: "org.gimp.GIMP".to_string(),
                window_titles: vec![],
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
        ],
        floating_is_blacklist: false,
        float_small_windows: true,
        small_window_size: 420,
        screen_padding_top: 24,
        screen_padding_right: 12,
        screen_padding_bottom: 24,
        screen_padding_left: 12,
        tiling_enabled: true,
        window_max_count: 5,
        ..Default::default()
    };

    let model = PreferencesModel::from_config(original, &localizer);

    // Verify pane model mappings
    assert!(model.general.window_margins);
    assert!(model.general.smart_window_margins);
    assert_eq!(model.general.window_margin_size, 14);
    assert_eq!(model.general.screen_padding.top, 24);
    assert_eq!(model.general.screen_padding.right, 12);
    assert_eq!(model.general.screen_padding.bottom, 24);
    assert_eq!(model.general.screen_padding.left, 12);
    assert_eq!(model.general.window_minimum_width, 200);
    assert_eq!(model.general.window_minimum_height, 150);
    assert_eq!(model.floating.small_window_threshold, 420);

    assert_eq!(
        model.layouts.active_cycle,
        vec![LayoutId::TwoPane, LayoutId::Bsp, LayoutId::Maximized]
    );

    assert_eq!(model.floating.applications.len(), 2);
    assert!(!model.floating.is_blacklist);
    assert_eq!(model.floating.small_window_threshold, 420);
}

#[test]
fn the_placeholder_model_starts_with_one_main_pane_at_half_the_screen() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    assert_eq!(model.main_pane_count, 1);
    assert_eq!(model.main_pane_ratio_percent, 50);
}

/// Each control reports its own change variant: the values are all different,
/// so a control wired to its neighbour's change shows.
#[test]
fn each_control_emits_its_own_change() {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::from_config(Settings::default(), &localizer);
    let change = |id: &str, edit: Edit| change_for(id, edit, &model, &localizer);

    assert_eq!(
        change("layouts.min-width", Edit::Number(222)),
        Some(Ok(PreferencesChange::SetWindowMinimumWidth(222)))
    );
    assert_eq!(
        change("layouts.min-height", Edit::Number(333)),
        Some(Ok(PreferencesChange::SetWindowMinimumHeight(333)))
    );
    assert_eq!(
        change("layouts.max-count", Edit::Number(7)),
        Some(Ok(PreferencesChange::SetWindowMaxCount(7)))
    );
    assert_eq!(
        change("tiling.outer-margins", Edit::Toggle(true)),
        Some(Ok(PreferencesChange::SetWindowMargins(true)))
    );
    assert_eq!(
        change("spacing.smart-margins", Edit::Toggle(true)),
        Some(Ok(PreferencesChange::SetSmartWindowMargins(true)))
    );
    assert_eq!(
        change("window-rules.blacklist", Edit::Choice(0)),
        Some(Ok(PreferencesChange::SetFloatingIsBlacklist(true)))
    );
    assert_eq!(
        change("window-rules.blacklist", Edit::Choice(1)),
        Some(Ok(PreferencesChange::SetFloatingIsBlacklist(false)))
    );
    let Some(Ok(PreferencesChange::SetRules(fields))) =
        change("window-rules.small-threshold", Edit::Text("444".into()))
    else {
        panic!("the threshold edit must set the rules");
    };
    assert_eq!(fields.small_window_threshold, Some(444));
}

#[test]
fn the_per_monitor_switch_needs_two_monitors_and_a_session_that_backs_it() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.outputs = vec!["A".to_owned(), "B".to_owned()];
    assert!(model.per_monitor_switch_offered());
    model.outputs.truncate(1);
    assert!(!model.per_monitor_switch_offered());
    model.outputs.clear();
    assert!(!model.per_monitor_switch_offered());
    // A session that cannot back the arrangement offers no switch, even with two monitors.
    model.outputs = vec!["A".to_owned(), "B".to_owned()];
    model.general.unavailable.insert(
        tessera_ui::preferences::edit::ControlId::Arrangement
            .id()
            .to_owned(),
        "not here".to_owned(),
    );
    assert!(!model.per_monitor_switch_offered());
}
