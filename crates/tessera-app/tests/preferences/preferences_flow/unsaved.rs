// SPDX-License-Identifier: GPL-3.0-or-later
//! What the settings window says after a save that failed is true for each change it can send: a
//! setting is in force and reaches the file later, an edit of a list of rules went back, and an
//! agent has no right that the file does not give it.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use serde_json::Value;
use tessera_app::message_ids;
use tessera_app::wiring::{Input, preferences_model, preferences_on_change};
use tessera_app_test_support::assert_eq;
use tessera_core::layout::LayoutId;
use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::ids::{
    UI_FEEDBACK_NOT_SAVED, UI_FEEDBACK_NOT_SAVED_TOAST, UI_FEEDBACK_RULE_NOT_SAVED_TOAST,
};
use tessera_settings::shortcuts::CommandBinding;
use tessera_settings::{
    McpMode, NotificationStyle, RemovedFloatingRule, SmartGapsMode, ThemePreference, UiStyle,
    WindowDecorations,
};
use tessera_ui::preferences::{RuleCondition, RuleEffect, RuleFields, RuleSource};
use tessera_ui::{ArrangementChoice, Margins, Notifier, PreferencesChange as C};

use super::common::{Fixture, Recorder, apply_change, assignment_row, block_saves, fixture};

const CONFIG: &str = "layouts: [tall, wide]\naccent-follow: false\nmcp-allowed-tools: [removed_tool]\nfloating:\n  - id: one\n    window-titles: [\"a\"]\n  - two\nworkspace-assignments:\n  - id: mail\n    workspace: 1\n  - id: chat\n    workspace: 0\n";

/// One new value for each setting that the configuration file holds.
fn settings() -> Vec<C> {
    let layout = LayoutId::Wide;
    let fx = fixture(CONFIG);
    let mut bindings = preferences_model(&fx.session).bindings.unwrap();
    let mut commands = bindings
        .commands
        .values_mut()
        .filter(|binding| matches!(binding, CommandBinding::Key(_)));
    std::mem::swap(commands.next().unwrap(), commands.next().unwrap());
    vec![
        C::SelectLayout(layout),
        C::OnOutput {
            output: 1,
            change: Box::new(C::SelectLayout(layout)),
        },
        C::CycleLayout { forward: true },
        C::SetArrangement(ArrangementChoice::IndependentPerOutput),
        C::SetMargins(Margins {
            top: 14,
            right: 14,
            bottom: 14,
            left: 14,
        }),
        C::SetWindowMargins(true),
        C::SetPadding(20),
        C::SetPaddingSides {
            top: 4,
            right: 8,
            bottom: 12,
            left: 16,
        },
        C::SetHudDuration(2500),
        C::SetMainPaneCount(2),
        C::SetMainPaneRatio(70),
        C::SetRules(RuleFields {
            float_rules: "one, two, three".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: Some(300),
        }),
        C::SetShortcut {
            shortcut: tessera_ui::preferences::ShortcutAction::FocusMain,
            accelerator: "<Control><Alt>p".into(),
        },
        C::SetCommandShortcut {
            command: "focus-ccw".into(),
            accelerator: String::new(),
        },
        C::SetModifierGroup {
            group: 1,
            modifiers: vec!["control".into()],
        },
        C::SetBindings(Box::new(bindings)),
        C::SetMouseFollowsFocus(true),
        C::SetFocusFollowsMouse(true),
        C::SetMouseSwapsWindows(!tessera_settings::MOUSE_SWAPS_WINDOWS_DEFAULT),
        C::SetMouseResizesWindows(!tessera_settings::MOUSE_RESIZES_WINDOWS_DEFAULT),
        C::SetSmartWindowMargins(true),
        C::SetWindowMinimumWidth(120),
        C::SetWindowMinimumHeight(90),
        C::SetWindowMaxCount(3),
        C::SetNewWindowsToMain(true),
        C::SetFollowSpaceThrownWindows(false),
        C::SetReturnMonitor(false),
        C::SetWorkspaceAutoBackAndForth(true),
        C::SetDisablePaddingOnBuiltinDisplay(
            !tessera_settings::DISABLE_PADDING_ON_BUILTIN_DISPLAY_DEFAULT,
        ),
        C::SetRestoreLayoutsOnLaunch(false),
        C::SetPerWorkspaceLayouts(false),
        C::SetWorkspaceLayout {
            workspace: 0,
            layout,
        },
        C::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "B".into(),
            layout,
        },
        C::SetWorkspaceAssignments(vec![assignment_row("music", &["b"], 1)]),
        C::SetHideMenuBarIcon(true),
        C::SetIgnoreMenuBar(true),
        C::SetWindowResizeStep(10.0),
        C::SetEnablesLayoutHud(false),
        C::SetEnablesLayoutHudOnSpaceChange(false),
        C::SetEnablesWindowCountHud(true),
        C::SetDebugLayoutInfo(true),
        C::SetFloatingIsBlacklist(false),
        C::SetLayoutCycle(vec![LayoutId::Wide, LayoutId::Tall]),
        C::SetNotificationStyle(NotificationStyle::Hud),
        C::SetOverflowPolicy(OverflowPolicy::Float),
        C::SetOverflowHudWarning(true),
        C::SetWindowSessionsLaunch(false),
        C::SetLayoutSuggestions(false),
        C::SetCenteredMaxWidth(45),
        C::SetAdaptiveColumnMinWidth(200),
        C::SetUiStyle(UiStyle::new("gtk")),
        C::SetLanguage(Some("pt-BR")),
        C::SetWindowDecorations(WindowDecorations::HideTiled),
        C::SetSmartGaps(SmartGapsMode::SingleTiled),
        C::SetTheme(ThemePreference::Dark),
        C::SetAccentFollow(true),
        C::SetAccentColor("#336699".into()),
        C::SetMcpEnabled(true),
        C::SetNotifyNewVersion(true),
        C::SetTilingEnabled(false),
    ]
}

/// The edits that name a rule by its position, or add one: done twice they give another list.
fn list_edits(fx: &Fixture) -> Vec<C> {
    let floating = RuleSource::Floating { index: 0 };
    let effect = RuleEffect::Float;
    vec![
        C::AddRule {
            app: "three".into(),
            condition: RuleCondition::App,
            effect: effect.clone(),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
        C::ReplaceRule {
            source: floating,
            title_position: 0,
            app: "three".into(),
            condition: RuleCondition::App,
            effect,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
        C::RemoveFloatingRule { index: 0 },
        C::SetFloatingRuleTitles {
            index: 0,
            titles: vec!["c".into()],
        },
        C::RestoreFloatingRule {
            removed: RemovedFloatingRule {
                bundle: fx.session.config().floating[1].clone(),
                template: None,
                index: 0,
            },
        },
        C::SetRuleEnabled {
            source: floating,
            enabled: false,
        },
        C::RemoveWorkspaceAssignment { index: 0 },
        C::MoveWorkspaceAssignment { index: 0, to: 1 },
        C::RestoreWorkspaceAssignment {
            index: 0,
            row: assignment_row("music", &[], 1),
        },
    ]
}

fn permissions(mode: McpMode) -> C {
    C::SetMcpPermissions {
        mode,
        tools: vec!["removed_tool".into()],
    }
}

/// The changes that write no setting: commands, windows, folders and the licence. Three more
/// have their own answer: the system keeps the start at login, a contributed page its own state, and
/// the first question tells a failed save in its own notice.
const NO_SETTING: [&str; 35] = [
    "CheckNewVersion",
    "WelcomeShown",
    "SetWelcomeStartAtLogin",
    "PressWelcome",
    "OpenPreferences",
    "FocusMain",
    "SwapFocused",
    "SelectScope",
    "ApplyRuleToOpenWindows",
    "OpenCustomLayoutsFolder",
    "OpenConfigFolder",
    "OpenConfigFile",
    "RetryConfiguration",
    "OpenLogFolder",
    "SaveNow",
    "ReevaluateWindows",
    "ReloadConfiguration",
    "RegisterShortcuts",
    "TestNotification",
    "UndoLastAgentAction",
    "OpenNotificationSettings",
    "OpenAutostartSettings",
    "ResetLayouts",
    "Relaunch",
    "ShowShortcuts",
    "Quit",
    "MoveWindowToArea",
    "MoveWindowToMonitor",
    "ActivateLicense",
    "ConfirmInstallation",
    "RemoveLicense",
    "DeactivateSeat",
    "StopLicenseWait",
    "SetAutostart",
    "Contributed",
];
/// A suggestion needs a display that has one. Its answer is saved like a layout of a monitor.
const SUGGESTIONS: [&str; 3] = [
    "ApplyLayoutSuggestion",
    "DismissLayoutSuggestion",
    "AnswerSwap",
];

fn name(change: &C) -> String {
    match serde_json::to_value(change).unwrap() {
        Value::String(name) => name,
        Value::Object(fields) => fields.keys().next().unwrap().clone(),
        other => panic!("{other}"),
    }
}

/// A new change of the window fails here until it is in one of the lists.
#[test]
fn each_change_of_the_window_is_in_one_list() {
    let refused = serde_json::from_str::<C>(r#"{"?":null}"#).unwrap_err();
    let refused = refused.to_string();
    let every: BTreeSet<_> = refused.split('`').skip(3).step_by(2).collect();
    let fx = fixture(CONFIG);
    let sampled = settings().into_iter().chain(list_edits(&fx));
    let sampled = sampled.chain([permissions(McpMode::Control)]);
    let sampled: Vec<_> = sampled.map(|change| name(&change)).collect();
    let listed = sampled.iter().map(String::as_str);
    let listed: BTreeSet<_> = listed.chain(NO_SETTING).chain(SUGGESTIONS).collect();
    assert_eq!(listed, every);
}

/// The session and the file are in the end as after a save that worked at once.
#[test]
fn each_setting_whose_save_failed_is_in_force_and_saved_later() {
    for change in settings() {
        assert_eq!(change.not_saved_toast_id(), UI_FEEDBACK_NOT_SAVED_TOAST);
        let [saved, failed] = [false, true].map(|fails| {
            let mut fx = fixture(CONFIG);
            let before = fx.session.config().clone();
            if fails {
                block_saves(&fx.config);
            }
            let answer = apply_change(&mut fx.session, change.clone());
            // The main pane is saved a moment later, and a failure is a notice then.
            let later = matches!(change, C::SetMainPaneCount(_) | C::SetMainPaneRatio(_));
            match answer {
                Err(error) => assert!(fails && error.is_config_save(), "{change:?}: {error}"),
                Ok(_) => assert!(!fails || later, "{change:?} says that it is saved"),
            }
            let in_force = fx.session.config().clone();
            assert!(in_force != before, "{change:?} is not in force");
            let policy = (*fx.session.state().policy).clone();
            let layouts = fx.session.state().layouts().clone();
            if fails {
                std::fs::remove_dir(&fx.config).unwrap();
                std::fs::write(&fx.config, CONFIG).unwrap();
            }
            fx.session.handle(Input::Shutdown).result.unwrap();
            // The order of new keys in the file may differ.
            let file = tessera_config::load_config(&fx.config).unwrap().0;
            (in_force, policy, layouts, file)
        });
        assert_eq!(failed, saved, "{change:?}");
    }
}

#[test]
fn each_edit_of_a_list_whose_save_failed_goes_back_and_says_so() {
    for change in list_edits(&fixture(CONFIG)) {
        assert_eq!(
            change.not_saved_toast_id(),
            UI_FEEDBACK_RULE_NOT_SAVED_TOAST
        );
        let mut fx = fixture(CONFIG);
        let before = fx.session.config().clone();
        block_saves(&fx.config);
        let error = apply_change(&mut fx.session, change.clone()).unwrap_err();
        assert!(error.is_config_save(), "{change:?}: {error}");
        assert_eq!(fx.session.config(), &before, "{change:?}");
    }
}

/// The file gets a right that was taken away later, and never one that was refused.
#[test]
fn a_permission_whose_save_failed_only_takes_rights_away() {
    use McpMode::{Control, ReadOnly};
    for (before, asked) in [(ReadOnly, Control), (Control, ReadOnly)] {
        let text = match before {
            Control => format!("{CONFIG}mcp-mode: control\n"),
            ReadOnly => format!("{CONFIG}mcp-mode: read-only\n"),
        };
        let mut fx = fixture(&text);
        let change = permissions(asked);
        assert_eq!(change.not_saved_toast_id(), UI_FEEDBACK_NOT_SAVED);
        block_saves(&fx.config);
        let error = apply_change(&mut fx.session, change).unwrap_err();
        assert!(error.is_config_save(), "{error}");
        assert_eq!(fx.session.config().mcp_mode(), ReadOnly);
        std::fs::remove_dir(&fx.config).unwrap();
        std::fs::write(&fx.config, &text).unwrap();
        fx.session.handle(Input::Shutdown).result.unwrap();
        let file = tessera_config::load_config(&fx.config).unwrap().0;
        assert_eq!(file.mcp_mode(), ReadOnly, "{before:?}");
    }
}

/// The main pane still waits for its normal save when the save of the rule fails.
#[test]
fn the_notice_of_a_rule_whose_save_failed_does_not_say_that_it_applies() {
    for change in list_edits(&fixture(CONFIG)) {
        let mut fx = fixture(CONFIG);
        // The time stands still: on a slow computer the save of the main pane came due first.
        fx.manual_clock();
        apply_change(&mut fx.session, C::SetMainPaneCount(2)).unwrap();
        block_saves(&fx.config);
        let told = Rc::new(Recorder::default());
        let session = Rc::new(RefCell::new(fx.session));
        let on_change = preferences_on_change(
            session.clone(),
            Rc::default(),
            Rc::new(RefCell::new(Notifier::with_strategies(
                NotificationStyle::Hud,
                told.clone(),
                told.clone(),
            ))),
            Rc::new(Cell::new("en")),
            tessera_i18n::LocaleEnv::default(),
        );
        on_change(change.clone()).unwrap_err();
        let expected = tessera_i18n::Localizer::with_locale("en").text(message_ids::CONFIG_SAVE);
        let notices = session.borrow_mut().handle(Input::Tick).feedback;
        let causes: Vec<_> = notices.iter().map(|n| n.detail.as_deref()).collect();
        assert_eq!(causes, [Some(expected.as_str())], "{change:?}");
    }
}
