// SPDX-License-Identifier: GPL-3.0-or-later
//! Preferences persistence round-trip: edits made through the single
//! preferences entry point reach an isolated YAML file, the unknown `x-*`
//! extension keys survive them untouched, and loading that file again rebuilds
//! exactly the edited preferences model.
//!
//! The neutral model has the sections General, Layouts, Shortcuts, Floating,
//! Mouse and Debug. The controls named "Windows", "Workspaces" and "Margins"
//! are rows of those sections (minimum sizes and floating rules, per-workspace
//! layouts and assignments, margins and padding); there is no Scripts section
//! or script-valued preference to persist.

#[allow(unused_imports)]
use crate::config::common;

use common::{Fixture, apply_change, fixture, reopen};
use tessera_app::wiring::preferences_model;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::WorkspaceAssignmentRow;
use tessera_ui::{Margins, PreferencesChange, PreferencesModel, RuleFields, ShortcutAction};

const SEED: &str = "layouts:\n  - tall\n  - wide\nx-vendor-note: keep-me\nx-vendor-nested:\n  list: [1, 2, 3]\n  flag: true\n  ratio: 0.25\n";
const EXTENSION_KEYS: [&str; 2] = ["x-vendor-nested", "x-vendor-note"];
const UNSUPPORTED_KEY: &str = "error-config-unsupported-key";

/// Every edit the sections can make, in the order the window reports them.
fn edits() -> Vec<PreferencesChange> {
    vec![
        // General
        PreferencesChange::SetNewWindowsToMain(true),
        PreferencesChange::SetEnablesLayoutHud(false),
        PreferencesChange::SetRestoreLayoutsOnLaunch(true),
        // Layouts
        PreferencesChange::SetLayoutCycle(vec![LayoutId::Tall, LayoutId::Column]),
        PreferencesChange::SetWindowResizeStep(7.5),
        // Windows
        PreferencesChange::SetWindowMinimumWidth(320),
        PreferencesChange::SetWindowMinimumHeight(240),
        PreferencesChange::SetWindowMaxCount(6),
        PreferencesChange::SetRules(RuleFields {
            float_rules: "Calculator, Settings".into(),
            include_rules: String::new(),
            exclude_rules: String::new(),
            small_window_threshold: None,
        }),
        // Workspaces
        PreferencesChange::SetPerWorkspaceLayouts(true),
        PreferencesChange::SetWorkspaceLayout {
            workspace: 1,
            layout: LayoutId::Wide,
        },
        PreferencesChange::SetWorkspaceAssignments(vec![WorkspaceAssignmentRow {
            enabled: true,
            id: "Browser".into(),
            window_titles: vec!["Invoice .*".into()],
            workspace: 2,
        }]),
        // Margins
        PreferencesChange::SetMargins(Margins {
            top: 8,
            right: 8,
            bottom: 8,
            left: 8,
        }),
        PreferencesChange::SetPadding(12),
        // Shortcuts
        PreferencesChange::SetShortcut {
            shortcut: ShortcutAction::FocusMain,
            accelerator: "<Control><Alt>p".into(),
        },
        // Mouse
        PreferencesChange::SetMouseFollowsFocus(true),
        PreferencesChange::SetMouseSwapsWindows(true),
        // Debug
        PreferencesChange::SetDebugLayoutInfo(true),
    ]
}

/// A session over the seeded file with every edit applied and saved.
fn edited() -> Fixture {
    let mut fx = fixture(SEED);
    for change in edits() {
        apply_change(&mut fx.session, change.clone())
            .unwrap_or_else(|error| panic!("{change:?} was refused: {error}"));
    }
    fx
}

/// The panes a reload must rebuild; the selected layout, tab, and runtime
/// registration results are session state, not configuration.
fn persisted_panes(model: &PreferencesModel) -> impl PartialEq + std::fmt::Debug + use<'_> {
    (
        &model.general,
        &model.layouts,
        &model.shortcuts.rows,
        &model.floating,
        &model.mouse,
        model.debug.debug_layout_info,
        model.per_workspace_layouts,
        &model.workspace_layout_rows,
        &model.workspace_assignment_rows,
    )
}

#[test]
fn edits_across_sections_persist_and_extension_keys_survive_untouched() {
    let fx = fixture(SEED);
    let before = tessera_config::load_config(&fx.config).unwrap().0;
    let seeded: Vec<_> = EXTENSION_KEYS
        .iter()
        .map(|key| (*key, before.extra.get(*key).cloned().expect("seeded key")))
        .collect();
    let mut fx = fx;
    for change in edits() {
        apply_change(&mut fx.session, change.clone())
            .unwrap_or_else(|error| panic!("{change:?} was refused: {error}"));
    }

    let (loaded, diagnostics) = tessera_config::load_config(&fx.config).unwrap();

    for (key, value) in seeded {
        assert_eq!(loaded.extra.get(key), Some(&value), "{key} must survive");
    }
    let mut reported: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.code, UNSUPPORTED_KEY, "{diagnostic:?}");
            diagnostic.field.as_deref().unwrap_or_default()
        })
        .collect();
    reported.sort_unstable();
    assert_eq!(
        reported, EXTENSION_KEYS,
        "only the extension keys are reported"
    );

    let text = std::fs::read_to_string(&fx.config).unwrap();
    assert!(text.contains("x-vendor-note: keep-me"), "{text}");
    assert!(text.contains("ratio: 0.25"), "{text}");
    assert_eq!(loaded.window_minimum_width, 320);
    assert_eq!(loaded.window_minimum_height, 240);
    assert_eq!(loaded.window_max_count, 6);
    assert_eq!(loaded.layouts, [LayoutId::Tall, LayoutId::Column]);
    assert_eq!(loaded.screen_padding_top, 12);
    assert_eq!(loaded.window_margin_size, 8);
    assert!(loaded.window_margins);
    assert_eq!(loaded.window_workspaces()[0].id, "Browser");
    assert_eq!(loaded.workspace_layouts().get(&1), Some(&LayoutId::Wide));
    let preferences = loaded.preferences().unwrap();
    assert!(preferences.new_windows_to_main);
    assert!(!preferences.enables_layout_hud);
    assert!(preferences.per_workspace_layouts);
    assert!(preferences.mouse_follows_focus);
    assert!((preferences.window_resize_step - 7.5).abs() < f64::EPSILON);
    assert!(
        text.contains("<Control><Alt>p") || text.contains("key: p"),
        "{text}"
    );
}

#[test]
fn reloading_the_saved_file_rebuilds_the_exact_edited_model() {
    let fx = edited();

    let (loaded, _) = tessera_config::load_config(&fx.config).unwrap();
    assert_eq!(&loaded, fx.session.config());
    let restarted = reopen(&fx.config, &fx.shared);
    let edited_model = preferences_model(&fx.session);
    let reloaded_model = preferences_model(&restarted);
    assert_eq!(
        persisted_panes(&reloaded_model),
        persisted_panes(&edited_model)
    );
}

#[test]
fn saving_the_reloaded_configuration_reproduces_the_file_byte_for_byte() {
    let fx = edited();
    let saved = std::fs::read(&fx.config).unwrap();
    let (loaded, _) = tessera_config::load_config(&fx.config).unwrap();

    tessera_config::save_config(&fx.config, &loaded).unwrap();

    assert_eq!(std::fs::read(&fx.config).unwrap(), saved);
}

/// The page offers a resize step up to 100 %, so a file that holds it starts Tessera.
#[rstest::rstest]
#[case::smallest(1.0)]
#[case::largest(100.0)]
fn each_end_of_the_resize_step_works_now_and_after_a_restart(#[case] percent: f64) {
    let mut fx = fixture(common::CONFIG);
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowResizeStep(percent),
    )
    .unwrap();
    assert_eq!(fx.session.state().policy.resize_step, percent / 100.0);

    let mut again = reopen(&fx.config, &fx.shared);
    assert_eq!(again.state().policy.resize_step, percent / 100.0);
    again
        .handle(tessera_app::wiring::Input::Command(
            tessera_core::commands::Command::ExpandMain,
        ))
        .result
        .map(drop)
        .unwrap();
}

#[rstest::rstest]
#[case::whole_area("100", 1.0)]
#[case::outside_the_range("250", 0.05)]
fn a_stored_resize_step_never_stops_the_start(#[case] stored: &str, #[case] step: f64) {
    let fx = fixture(&format!("{}window-resize-step: {stored}\n", common::CONFIG));
    assert_eq!(fx.session.state().policy.resize_step, step);
}
