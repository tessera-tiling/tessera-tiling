// SPDX-License-Identifier: GPL-3.0-or-later
//! Preference flags and numbers: every typed key round-trips, malformed values
//! fail instead of being coerced, and the stored spelling survives a save.

use std::fs;

use crate::support::load_text as load;

use tessera_config::{
    AppConfig, CONFIG_KEYS, ConfigError, InvalidReason, KeyKind, PREFERENCE_KEYS, RawValue,
    is_known_key, is_preference_key, load_config, save_config,
};
use tessera_settings::{
    LanguagePreference, MOUSE_SWAPS_WINDOWS_DEFAULT, NotificationStyle, UiStyle,
    WINDOW_RESIZE_STEP_DEFAULT, WindowDecorations, overflow_policy_key,
};

#[test]
fn count_and_resize_step_are_persisted_without_truncation() {
    let config =
        load("window-max-count: 4.0\nwindow-resize-step: 2.5\ntiling-enabled: false\n").unwrap();
    assert_eq!(config.window_max_count, 4);
    assert!(!config.tiling_enabled);
    assert!(!config.extra.contains_key("window-max-count"));
    assert_eq!(config.preferences().unwrap().window_resize_step, 2.5);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    assert_eq!(load_config(&path).unwrap().0, config);
}

#[test]
fn different_padding_sides_are_preserved_and_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    let config = AppConfig {
        screen_padding_top: 1,
        screen_padding_right: 2,
        screen_padding_bottom: 3,
        screen_padding_left: 4,
        ..AppConfig::default()
    };

    save_config(&path, &config).unwrap();
    let reloaded = load_config(&path).unwrap().0;
    assert_eq!(
        (
            reloaded.screen_padding_top,
            reloaded.screen_padding_right,
            reloaded.screen_padding_bottom,
            reloaded.screen_padding_left,
        ),
        (1, 2, 3, 4)
    );
}

#[test]
fn preferences_cover_all_flags_and_preserve_unknown_values() {
    let text = "mouse-follows-focus: true\nfocus-follows-mouse: true\nmouse-swaps-windows: true\nmouse-resizes-windows: true\ndebug-layout-info: true\nrestore-layouts-on-launch: false\nlayout-suggestions: false\nnew-windows-to-main: true\nfollow-space-thrown-windows: false\ndisable-padding-on-builtin-display: true\nhide-menu-bar-icon: true\nignore-menu-bar: true\nenables-layout-hud: false\nenables-layout-hud-on-space-change: false\nenables-window-count-hud: true\nuse-canary-build: true\ndisable-dotfile-conflict-warning: true\nfuture: {nested: [true, null, 2.5, '1']}\n";
    let config = load(text).unwrap();
    let prefs = config.preferences().unwrap();
    assert!(prefs.mouse_follows_focus && prefs.focus_follows_mouse);
    assert!(prefs.mouse_swaps_windows && prefs.mouse_resizes_windows);
    assert!(prefs.debug_layout_info && prefs.new_windows_to_main);
    assert!(!prefs.restore_layouts_on_launch && !prefs.follow_space_thrown_windows);
    assert!(!prefs.layout_suggestions);
    assert!(prefs.disable_padding_on_builtin_display && prefs.hide_menu_bar_icon);
    assert!(prefs.ignore_menu_bar && prefs.enables_window_count_hud);
    assert!(!prefs.enables_layout_hud && !prefs.enables_layout_hud_on_space_change);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(config, reloaded);
    for key in [
        "use-canary-build",
        "disable-dotfile-conflict-warning",
        "future",
    ] {
        assert!(diagnostics.iter().any(|d| d.field.as_deref() == Some(key)));
    }
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("mouse-swaps-windows"))
    );
}

#[test]
fn malformed_settings_fail_instead_of_coercing_or_clamping() {
    // `None`: the YAML decoder refuses the scalar (a parse error); `Some`: the
    // value decodes but the setting refuses it, for exactly this reason.
    for (text, reason) in [
        ("window-max-count: -1", None),
        ("window-max-count: 1.5", None),
        ("window-max-count: 4294967296", None),
        ("window-max-count: null", None),
        ("window-resize-step: .nan", None),
        ("window-resize-step: .inf", None),
        (
            "window-resize-step: '5'",
            Some(InvalidReason::InvalidPreferenceType),
        ),
        (
            "window-resize-step: true",
            Some(InvalidReason::InvalidPreferenceType),
        ),
        (
            "mouse-swaps-windows: 'true'",
            Some(InvalidReason::InvalidPreferenceType),
        ),
        (
            "restore-layouts-on-launch: 1",
            Some(InvalidReason::InvalidPreferenceType),
        ),
        (
            "focus-follows-mouse: null",
            Some(InvalidReason::InvalidPreferenceType),
        ),
        ("mod1: option", Some(InvalidReason::ExpectedModifierList)),
        ("mod3: [5]", Some(InvalidReason::ExpectedModifierStrings)),
    ] {
        match (load(text), reason) {
            (Err(ConfigError::Parse { .. }), None) => {}
            (Err(ConfigError::Invalid { reason: found, .. }), Some(expected)) => {
                assert_eq!(found, expected, "{text}");
            }
            (other, _) => panic!("{text}: unexpected {other:?}"),
        }
    }
    for step in ["1", "50", "75.5", "100"] {
        assert!(load(&format!("window-resize-step: {step}")).is_ok());
    }
}

/// Every typed preference key, with a non-default value where it is legal.
const ALL_PREFERENCE_KEYS: &str = "\
window-resize-step: 12.5
hud-duration-ms: 900
centered-max-width-percent: 75
adaptive-column-min-width-mm: 250
mouse-follows-focus: true
focus-follows-mouse: true
mouse-swaps-windows: true
mouse-resizes-windows: true
enables-layout-hud: false
enables-layout-hud-on-space-change: false
enables-window-count-hud: true
debug-layout-info: true
restore-layouts-on-launch: false
independent-layouts-per-output: true
layout-suggestions: false
active-layout: wide
new-windows-to-main: true
follow-space-thrown-windows: false
follow-monitor-thrown-windows: true
return-windows-with-monitor: true
disable-padding-on-builtin-display: true
hide-menu-bar-icon: true
ignore-menu-bar: true
language: pt-BR
notify-new-version: true
notification-style: hud
overflow-policy: float
overflow-hud-warning: true
per-workspace-layouts: false
ui-style: adwaita
theme: dark
accent-follow: false
accent-color: '#336699'
window-decorations: hide-tiled
mcp-enabled: true
mcp-mode: control
mcp-allowed-tools: [list_windows]
smart-gaps: single-tiled
window-sessions-launch: false
workspace-auto-back-and-forth: true
";

/// The layout memory per workspace is on unless the user turns it
/// off, so a document without the key reads as on and the fixture above, which
/// uses a non-default value for every key, spells it off.
#[test]
fn per_workspace_layouts_is_on_when_the_key_is_absent() {
    assert!(
        AppConfig::default()
            .preferences()
            .unwrap()
            .per_workspace_layouts
    );
    let config = load("mouse-follows-focus: true\n").unwrap();
    assert!(config.preferences().unwrap().per_workspace_layouts);
    let config = load("per-workspace-layouts: false\n").unwrap();
    assert!(!config.preferences().unwrap().per_workspace_layouts);
}

/// Following a window to another monitor is off unless the user turns it on,
/// and the saved choice survives a save and a reload.
#[test]
fn follow_monitor_thrown_windows_is_off_by_default_and_round_trips() {
    assert!(
        !AppConfig::default()
            .preferences()
            .unwrap()
            .follow_monitor_thrown_windows
    );
    let config = load("mouse-follows-focus: true\n").unwrap();
    assert!(!config.preferences().unwrap().follow_monitor_thrown_windows);
    let config = load("follow-monitor-thrown-windows: true\n").unwrap();
    assert!(config.preferences().unwrap().follow_monitor_thrown_windows);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    let (reloaded, _) = load_config(&path).unwrap();
    assert!(
        reloaded
            .preferences()
            .unwrap()
            .follow_monitor_thrown_windows
    );
}

/// The documented preference contract: a preference key is a typed preference,
/// never a decoded top-level setting, and it lives in [`AppConfig::extra`] while
/// the typed views decode it.
///
/// `CONVENTIONS.md` (*Configuration preference storage*) records why: promoting a preference to a direct
/// `AppConfig` field would break the source-compatible struct literals other
/// crates use, and promoting it to a typed `Document` field would canonicalize
/// the stored spelling (`10` becoming `10.0`) and change the roundtrip.
#[test]
fn preference_keys_live_in_extra_and_are_read_through_typed_views() {
    let preference_count = CONFIG_KEYS
        .iter()
        .filter(|entry| entry.kind == KeyKind::Preference)
        .count();
    assert_eq!(PREFERENCE_KEYS.len(), preference_count);
    let config = load(ALL_PREFERENCE_KEYS).unwrap();

    for key in PREFERENCE_KEYS {
        assert!(is_preference_key(key), "{key} must stay a typed preference");
        assert!(
            !is_known_key(key),
            "{key} must not become a decoded top-level setting"
        );
        assert!(
            config.extra.contains_key(key),
            "{key} must be preserved in the extension map"
        );
    }

    let preferences = config.preferences().unwrap();
    assert_eq!(preferences.window_resize_step, 12.5);
    assert_eq!(preferences.notification_style, NotificationStyle::Hud);
    assert_eq!(overflow_policy_key(preferences.overflow_policy), "float");
    assert!(preferences.mouse_follows_focus);
    assert!(preferences.mouse_swaps_windows);
    assert!(preferences.mouse_resizes_windows);
    assert!(preferences.overflow_hud_warning);
    assert!(!preferences.window_sessions_launch);
    assert!(!preferences.per_workspace_layouts);
    assert!(preferences.independent_layouts_per_output);
    assert_eq!(preferences.window_decorations, WindowDecorations::HideTiled);
    assert_eq!(preferences.language, "pt-BR");
    assert_eq!(preferences.active_layout, "wide");
    assert_eq!(
        preferences.smart_gaps,
        tessera_settings::SmartGapsMode::SingleTiled
    );
    assert!(preferences.workspace_auto_back_and_forth);
    assert!(is_preference_key("ui-style"));
    assert_eq!(preferences.ui_style, UiStyle::new("adwaita"));
    assert_eq!(preferences.accent_override(), Some([0x33, 0x66, 0x99]));

    assert_eq!(config.language(), LanguagePreference::Locale("pt-BR"));

    // One source of truth: the typed view decodes the stored key, so a direct
    // write is visible with no cached second copy.
    let mut direct = config.clone();
    direct
        .extra
        .insert("window-resize-step".into(), RawValue::Float(42.0));
    assert_eq!(direct.preferences().unwrap().window_resize_step, 42.0);
}

/// The stored spelling survives a save, which only holds while the value stays
/// a raw extension inside `extra` and is not re-serialized through a typed
/// field.
#[test]
fn saved_document_preserves_the_stored_preference_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(&path, "window-resize-step: 10\nmouse-follows-focus: true\n").unwrap();
    let config = load_config(&path).unwrap().0;
    assert_eq!(config.preferences().unwrap().window_resize_step, 10.0);

    save_config(&path, &config).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(
        saved.contains("window-resize-step: 10"),
        "the stored value must be written verbatim, not canonicalized: {saved}"
    );
    assert_eq!(load_config(&path).unwrap(), (config, Vec::new()));
}

/// A preference the user (or a caller) damaged never silently enables a
/// different effect: the shared default applies.
#[test]
fn an_undecodable_resize_step_makes_the_mouse_flags_fall_back_to_the_default() {
    assert_eq!(WINDOW_RESIZE_STEP_DEFAULT, 5.0);
    assert_eq!(
        AppConfig::default()
            .preferences()
            .unwrap()
            .window_resize_step,
        WINDOW_RESIZE_STEP_DEFAULT
    );

    let mut config = AppConfig::default();
    config
        .extra
        .insert("mouse-swaps-windows".into(), RawValue::Bool(true));
    config
        .extra
        .insert("window-resize-step".into(), RawValue::String("ten".into()));
    assert!(config.preferences().is_err());
    assert_eq!(config.mouse_swaps_windows(), MOUSE_SWAPS_WINDOWS_DEFAULT);
}

#[test]
fn count_boundaries_and_invalid_extension_collisions_are_transactional() {
    for count in [0, 1, u32::MAX] {
        let config = load(&format!("window-max-count: {count}")).unwrap();
        assert_eq!(config.window_max_count, count);
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    let mut config = AppConfig::default();
    save_config(&path, &config).unwrap();
    let original = fs::read(&path).unwrap();
    config
        .extra
        .insert("window-max-count".into(), RawValue::Integer(5));
    assert!(save_config(&path, &config).is_err());
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_configuration_without_mouse_settings_swaps_and_resizes_with_focus_follows_mouse_off() {
    // The defaults are platform-neutral: swap/resize are on for every non-GNOME desktop
    // and GNOME's focus-follows-mouse stays off because it is off everywhere.
    let config = load("window-max-count: 4").unwrap();
    assert!(config.mouse_swaps_windows());
    assert!(config.mouse_resizes_windows());
    assert!(!config.preferences().unwrap().focus_follows_mouse);
}

#[test]
fn yaml_1_1_boolean_words_still_set_boolean_preferences() {
    // The raw map reads only `true`/`false` as booleans so binding keys like
    // `n` stay text; a preference written as `yes`/`off` must keep working.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(&path, "enables-layout-hud: yes\nfocus-follows-mouse: off\n").unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    let prefs = config.preferences().unwrap();
    assert!(prefs.enables_layout_hud);
    assert!(!prefs.focus_follows_mouse);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn a_retired_key_is_not_reported_and_leaves_the_file_with_the_next_save() {
    for key in tessera_config::RETIRED_KEYS {
        assert!(!is_known_key(key));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yml");
        let text = format!("# mine\n{key}: false\nwindow-margin-size: 7\nmy-own-key: 1\n");
        fs::write(&path, &text).unwrap();
        let (mut config, diagnostics) = load_config(&path).unwrap();
        let reported: Vec<_> = diagnostics.iter().map(|d| d.field.as_deref()).collect();
        assert_eq!(reported, [Some("my-own-key")]);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text,
            "a start writes nothing"
        );
        config.window_margin_size = 9;
        save_config(&path, &config).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# mine\nwindow-margin-size: 9\nmy-own-key: 1\n"
        );
    }
}

#[test]
fn arrangement_switch_defaults_on_and_round_trips() {
    assert!(
        load("tiling-enabled: true\n")
            .unwrap()
            .preferences()
            .unwrap()
            .return_windows_with_monitor
    );
    let config = load("return-windows-with-monitor: false\n").unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    assert!(
        !load_config(&path)
            .unwrap()
            .0
            .preferences()
            .unwrap()
            .return_windows_with_monitor
    );
    use tessera_core::sync::{ConfigKey, SyncClass, class_of};
    assert_eq!(
        class_of(&ConfigKey::ReturnWindowsWithMonitor),
        SyncClass::Shared
    );
}
#[test]
fn notify_new_version_requires_consent() {
    assert!(
        !load("language: en\n")
            .unwrap()
            .preferences()
            .unwrap()
            .notify_new_version
    );
    assert!(
        load("notify-new-version: true\n")
            .unwrap()
            .preferences()
            .unwrap()
            .notify_new_version
    );
}

#[test]
fn session_shortcuts_round_trip_and_are_local() {
    let config = load("session-shortcuts: {desk: '<Control><Alt>1'}\n").unwrap();
    assert_eq!(config.session_shortcuts()["desk"], "<Control><Alt>1");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    assert_eq!(
        load_config(&path).unwrap().0.session_shortcuts(),
        config.session_shortcuts()
    );
}

#[test]
fn session_shortcuts_reject_an_existing_command_and_another_session() {
    use tessera_core::actions::chord::PrimaryModifier::Control;
    let mut config = AppConfig::default();
    assert!(
        config
            .set_session_shortcut("desk", "<Alt><Shift>j", Control)
            .is_err()
    );
    assert!(
        config
            .set_session_shortcut("desk", "<Shift>F9", Control)
            .is_err()
    );
    config
        .set_session_shortcut("desk", "<Control><Alt>F9", Control)
        .unwrap();
    assert!(
        config
            .set_session_shortcut("home", "<Alt><Control>F9", Control)
            .is_err()
    );
    assert!(
        config
            .set_shortcut("focus-ccw", "<Control><Alt>F9", Control)
            .is_err()
    );
}

#[test]
fn session_shortcuts_existing_keys_win_over_new_defaults_without_persisting_the_suppression() {
    use tessera_core::actions::chord::PrimaryModifier;
    use tessera_settings::shortcuts::CommandBinding;
    let mut config = load("session-shortcuts: {desk: '<Alt><Shift>j'}\n").unwrap();
    let bindings = config.bindings().unwrap();
    assert_eq!(bindings.commands["focus-ccw"], CommandBinding::Disabled);
    config.set_bindings(&bindings).unwrap();
    assert!(!config.extra.contains_key("focus-ccw"));
    config.move_session_shortcut("desk", Some("office"));
    assert_eq!(config.session_shortcuts()["office"], "<Alt><Shift>j");
    assert_eq!(
        config.bindings().unwrap().commands["focus-ccw"],
        CommandBinding::Disabled
    );
    config
        .set_session_shortcut("office", "", PrimaryModifier::Control)
        .unwrap();
    assert!(matches!(
        config.bindings().unwrap().commands["focus-ccw"],
        CommandBinding::Key(_)
    ));
}
