// SPDX-License-Identifier: GPL-3.0-or-later
//! Preferences announcements, HUD flags and the model snapshot for `tessera-app`.
//!
//! Covers:
//! - Announcement text for layout, scope and arrangement in `en` and `pt-BR`.
//! - The preferences model snapshot on every reopening.
//! - The layout, space-change and window-count HUD flags and their text.
//! - The fakes behind these tests declaring only what they implement.
//!
//! Change handling and refusals are in `changes`.

use std::path::PathBuf;

mod changes;
use tessera_app_test_support::harness as common;
mod fresh_load;
mod unsaved;

use common::{Recorder, apply_change};
use tessera_app::wiring::{Announcement, App, preferences_model};
use tessera_app::{AppError, message_ids};
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::{BackendError, BackendFactory, BackendRegistry, OutputId as BackendOutputId};
use tessera_backend::{OutputInfo, Probe, SessionDriver, Snapshot};
use tessera_core::WorkspaceId;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::{ArrangementChoice, PreferencesChange};

struct HeadlessFactory;
impl BackendFactory for HeadlessFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }
    fn probe(&self) -> Probe {
        Probe::available(
            common::INTERACTIVE_WINDOW_OPERATIONS
                .with(BackendOperation::GlobalHotkeyRegister)
                .with(BackendOperation::GlobalHotkeyUnregister),
        )
    }
    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(
            common::StaticDriver::new(headless_snapshot, common::OneWorkspace::new([], None))
                .hotkeys(),
        ))
    }
}

fn headless_snapshot() -> Snapshot {
    let left = tessera_core::geometry::Rect::new(0, 0, 512, 768).unwrap();
    let right = tessera_core::geometry::Rect::new(512, 0, 512, 768).unwrap();
    let workspace = WorkspaceId::new(0);
    common::snapshot_with(
        tessera_core::geometry::Rect::new(0, 0, 1024, 768).unwrap(),
        Some(tessera_backend::WindowId::new(101)),
        vec![
            common::window(101, BackendOutputId::new(1), left),
            common::window(102, BackendOutputId::new(2), right),
        ],
        vec![workspace],
        vec![
            OutputInfo {
                identity: None,
                output: BackendOutputId::new(1),
                name: "left".into(),
                frame: Some(left),
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                primary: true,
                connected: true,
                connector: None,
            },
            OutputInfo {
                identity: None,
                output: BackendOutputId::new(2),
                name: "right".into(),
                frame: Some(right),
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                primary: false,
                connected: true,
                connector: None,
            },
        ],
    )
}

static HEADLESS_FACTORY: HeadlessFactory = HeadlessFactory;

fn load_headless_session(
    path: PathBuf,
    locale: &str,
) -> Result<(App, Vec<tessera_config::ConfigDiagnostic>), AppError> {
    let registry = BackendRegistry::new().register(&HEADLESS_FACTORY);
    App::load_with_registry(path, locale, &registry)
}

/// Runs the production announcement path and returns the one text it delivered.
fn announced(announcement: Announcement, localizer: &Localizer) -> String {
    use std::rc::Rc;
    use tessera_settings::NotificationStyle;
    use tessera_ui::{NotificationStrategy, Notifier};

    let recorder = Rc::new(Recorder::default());
    let notifier = Notifier::with_strategies(
        NotificationStyle::System,
        Rc::clone(&recorder) as Rc<dyn NotificationStrategy>,
        Rc::new(Recorder::default()),
    );
    let (session, _config_path, _dir) = create_test_session().expect("a headless session");
    tessera_app::runtime::hud_controller::announce(&notifier, localizer, &session, announcement);
    let shown = recorder.0.borrow();
    assert_eq!(
        shown.len(),
        1,
        "one announcement, one notification: {shown:?}"
    );
    shown[0].clone()
}

/// Helper creating a temporary configuration file and attempting to load a [`App`].
fn create_test_session() -> Result<(App, PathBuf, tempfile::TempDir), AppError> {
    let unique_dir = tempfile::tempdir()
        .map_err(|e| AppError::with_detail(message_ids::CONFIG_PATH, e.to_string()))?;
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(
        &config_path,
        "layouts:\n  - tall\n  - wide\n  - column\n  - 3column-middle\n",
    )
    .map_err(|e| AppError::with_detail(message_ids::CONFIG_LOAD, e.to_string()))?;

    let (session, _) = load_headless_session(config_path.clone(), "en")?;
    Ok((session, config_path, unique_dir))
}

#[test]
fn test_announcement_layout_formatting_in_all_locales() {
    let layouts = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Maximized,
    ];

    for layout in layouts {
        let announcement = Announcement::Layout(layout);

        let en_localizer = Localizer::with_locale("en");
        let en_name = &tessera_ui::layout_label(layout, &en_localizer);
        let en_text = announced(announcement.clone(), &en_localizer);
        assert!(
            en_text.contains(en_name),
            "en HUD text '{en_text}' should contain '{en_name}'"
        );
        assert!(en_text.starts_with(
            &en_localizer.text_with_pairs("hud-layout-changed", &[("name", en_name.clone())],)
        ));

        let pt_localizer = Localizer::with_locale("pt-BR");
        let pt_name = &tessera_ui::layout_label(layout, &pt_localizer);
        let pt_text = announced(announcement.clone(), &pt_localizer);
        assert!(
            pt_text.contains(pt_name),
            "pt-BR HUD text '{pt_text}' should contain '{pt_name}'"
        );
        assert!(pt_text.starts_with(
            &pt_localizer.text_with_pairs("hud-layout-changed", &[("name", pt_name.clone())],)
        ));
    }
}

#[test]
fn test_announcement_scope_formatting_in_all_locales() {
    // All outputs
    let all_scope = Announcement::Scope(None);

    let en_localizer = Localizer::with_locale("en");
    let en_all_text = announced(all_scope.clone(), &en_localizer);
    assert_eq!(
        en_all_text,
        en_localizer.text_with_pairs(
            "hud-scope-changed",
            &[("name", en_localizer.text("ui-action-scope-all-outputs"))],
        ),
    );

    let pt_localizer = Localizer::with_locale("pt-BR");
    let pt_all_text = announced(all_scope.clone(), &pt_localizer);
    assert_eq!(
        pt_all_text,
        pt_localizer.text_with_pairs(
            "hud-scope-changed",
            &[("name", pt_localizer.text("ui-action-scope-all-outputs"))],
        ),
    );

    // Single output
    let single_scope = Announcement::Scope(Some("DP-1".to_string()));
    let en_single_text = announced(single_scope.clone(), &en_localizer);
    assert!(
        en_single_text.contains("DP-1"),
        "expected 'DP-1' in '{en_single_text}'"
    );
    let en_name = tessera_ui::scope_output_label(&en_localizer, "DP-1");
    assert!(
        en_single_text
            .starts_with(&en_localizer.text_with_pairs("hud-scope-changed", &[("name", en_name)]))
    );

    let pt_single_text = announced(single_scope.clone(), &pt_localizer);
    assert!(
        pt_single_text.contains("DP-1"),
        "expected 'DP-1' in '{pt_single_text}'"
    );
    let pt_name = tessera_ui::scope_output_label(&pt_localizer, "DP-1");
    assert!(
        pt_single_text
            .starts_with(&pt_localizer.text_with_pairs("hud-scope-changed", &[("name", pt_name)]))
    );
}

#[test]
fn test_announcement_arrangement_formatting_in_all_locales() {
    let en_localizer = Localizer::with_locale("en");
    let pt_localizer = Localizer::with_locale("pt-BR");
    let es_localizer = Localizer::with_locale("es");

    for (localizer, choice) in [
        (&en_localizer, ArrangementChoice::Shared),
        (&es_localizer, ArrangementChoice::Shared),
        (&pt_localizer, ArrangementChoice::Shared),
        (&en_localizer, ArrangementChoice::IndependentPerOutput),
        (&pt_localizer, ArrangementChoice::IndependentPerOutput),
        (&es_localizer, ArrangementChoice::IndependentPerOutput),
    ] {
        let key = match choice {
            ArrangementChoice::Shared => "ui-action-arrangement-shared",
            ArrangementChoice::IndependentPerOutput => "ui-action-arrangement-independent",
        };
        assert_eq!(
            announced(Announcement::Arrangement(choice), localizer),
            localizer.text_with_pairs("hud-arrangement-changed", &[("name", localizer.text(key))],),
        );
    }
}

#[test]
fn test_preferences_model_snapshot_reflects_config_and_state_on_every_opening() {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    // HUD, mouse and debug preferences that differ from every default, so the
    // snapshot can only match when it reads the real configuration.
    std::fs::write(
        &config_path,
        "layouts:\n  - tall\n  - wide\nmouse-follows-focus: true\nfocus-follows-mouse: true\nmouse-swaps-windows: true\nmouse-resizes-windows: true\nenables-layout-hud: false\nenables-layout-hud-on-space-change: false\nenables-window-count-hud: true\ndebug-layout-info: true\n",
    )
    .unwrap();

    let (mut session, _) =
        load_headless_session(config_path.clone(), "en").expect("test backend must be available");

    let snapshot = preferences_model(&session);

    // HUD options come from the configuration, not from the pane defaults.
    assert!(!snapshot.general.hud.enables_layout_hud);
    assert!(!snapshot.general.hud.enables_layout_hud_on_space_change);
    assert!(snapshot.general.hud.enables_window_count_hud);

    // Mouse options come from the configuration too.
    assert!(snapshot.mouse.mouse_follows_focus);
    assert!(snapshot.mouse.focus_follows_mouse);
    assert!(snapshot.mouse.mouse_swaps_windows);
    assert!(snapshot.mouse.mouse_resizes_windows);

    // The debug pane reflects the configured diagnostic flag and the live state.
    assert!(snapshot.debug.debug_layout_info);
    let summary = snapshot
        .debug
        .diagnostic_summary
        .as_ref()
        .expect("session snapshot");
    assert_eq!(summary.scope, snapshot.scope);
    assert_eq!(summary.arrangement, snapshot.arrangement);
    assert_eq!(summary.main_pane_count, snapshot.main_pane_count);
    assert_eq!(summary.outputs, snapshot.outputs);

    // Reopening the preferences window rebuilds the snapshot from the same
    // confirmed configuration and state.
    let reopened = preferences_model(&session);
    assert_eq!(reopened, snapshot);

    // The HUD is off in this configuration, so the change is confirmed
    // without an announcement.
    assert_eq!(
        apply_change(
            &mut session,
            PreferencesChange::SelectLayout(LayoutId::Wide),
        ),
        Ok(None)
    );
    let after_change = preferences_model(&session);
    assert_eq!(after_change.selected_layout, LayoutId::Wide);
    assert_eq!(
        after_change
            .debug
            .diagnostic_summary
            .as_ref()
            .map(|summary| summary.layout),
        Some(LayoutId::Wide)
    );
    assert_eq!(after_change.mouse, snapshot.mouse);
    assert_eq!(after_change.general.hud, snapshot.general.hud);
}

// --- Runtime gates for the HUD preferences (`tessera-yo4`) ---

/// Builds a headless session for a configuration document.
///
/// The session is the composition root's own runtime, so the gates proved
/// here are the ones the running controller uses.
fn hud_session(config_text: &str) -> (App, PathBuf, tempfile::TempDir) {
    let unique_dir = tempfile::tempdir().unwrap();
    let config_path = unique_dir.path().join("tessera.yml");
    std::fs::write(&config_path, config_text).unwrap();
    let (session, _) = load_headless_session(config_path.clone(), "en")
        .expect("the headless backend must be available");
    (session, config_path, unique_dir)
}

/// The layout HUD is announced while `enables-layout-hud` is on.
#[test]
fn layout_hud_is_announced_when_enabled_in_preferences() {
    let (mut session, _config_path, _dir) = hud_session("layouts:\n  - tall\n  - wide\n");

    let result = apply_change(
        &mut session,
        PreferencesChange::SelectLayout(LayoutId::Wide),
    );
    assert_eq!(result, Ok(Some(Announcement::Layout(LayoutId::Wide))));
    assert!(
        session.state().policy.layout_hud,
        "the runtime projection must follow the preference"
    );
}

/// The layout HUD stays silent while `enables-layout-hud` is off.
///
/// The announcement never reaches the notifier: the HUD the user turned off
/// does not speak up.
#[test]
fn layout_hud_is_suppressed_when_disabled_in_preferences() {
    let (mut session, _config_path, _dir) =
        hud_session("layouts:\n  - tall\n  - wide\nenables-layout-hud: false\n");

    let result = apply_change(
        &mut session,
        PreferencesChange::SelectLayout(LayoutId::Wide),
    );
    assert_eq!(
        result,
        Ok(None),
        "a disabled layout HUD must not produce an announcement"
    );
    assert!(
        !session.state().policy.layout_hud,
        "the runtime projection must follow the preference"
    );

    // The core does not even request the HUD.
    let mut state = session.state().clone();
    let applied = tessera_core::apply_command(
        &mut state,
        tessera_core::Command::SelectLayout(LayoutId::Wide),
    )
    .unwrap();
    assert!(
        !applied
            .effects
            .contains(&tessera_core::Effect::ShowLayoutHud),
        "the core must not request a layout HUD the user turned off: {applied:?}"
    );
}

/// Turning the flag off in the preferences window takes effect at once.
#[test]
fn disabling_the_layout_hud_preference_stops_the_next_announcement() {
    let (mut session, _config_path, _dir) = hud_session("layouts:\n  - tall\n  - wide\n");

    assert_eq!(
        apply_change(
            &mut session,
            PreferencesChange::SelectLayout(LayoutId::Wide)
        ),
        Ok(Some(Announcement::Layout(LayoutId::Wide)))
    );

    let result = apply_change(&mut session, PreferencesChange::SetEnablesLayoutHud(false));
    assert_eq!(result, Ok(None));
    assert!(!session.state().policy.layout_hud);

    assert_eq!(
        apply_change(
            &mut session,
            PreferencesChange::SelectLayout(LayoutId::Tall)
        ),
        Ok(None),
        "the announcement must stop once the flag is off"
    );
}

/// The feedback a confirmed switch to workspace 1 produces under `config`.
/// The switch is announced when the system confirms it, not when it is asked for.
fn feedback_after_workspace_switch(config: &str) -> Vec<String> {
    let mut fx = common::fixture(config);
    fx.take_feedback();
    let mut feedback = common::execute_confirmed(
        &mut fx.session,
        &fx.shared,
        tessera_core::Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    feedback.extend(fx.take_feedback());
    feedback
}

/// The workspace change honours `enables-layout-hud-on-space-change`.
#[test]
fn space_change_layout_hud_respects_its_own_flag() {
    let feedback = feedback_after_workspace_switch(
        "layouts:\n  - tall\nenables-layout-hud: true\nenables-layout-hud-on-space-change: false\n",
    );
    assert!(
        feedback.is_empty(),
        "the space-change flag off must silence the layout HUD: {feedback:?}"
    );

    let feedback = feedback_after_workspace_switch(
        "layouts:\n  - tall\nenables-layout-hud: true\nenables-layout-hud-on-space-change: true\n",
    );
    assert_eq!(
        feedback.len(),
        1,
        "the space-change flag on must announce the layout: {feedback:?}"
    );
    let name = tessera_ui::layout_label(LayoutId::Tall, &Localizer::with_locale("en"));
    assert!(feedback[0].contains(&name), "{feedback:?}");
}

/// The space-change flag never overrides the layout HUD flag itself.
#[test]
fn space_change_layout_hud_stays_silent_when_the_layout_hud_is_off() {
    let feedback = feedback_after_workspace_switch(
        "layouts:\n  - tall\nenables-layout-hud: false\nenables-layout-hud-on-space-change: true\n",
    );
    assert!(
        feedback.is_empty(),
        "the layout HUD flag off must silence the space change too: {feedback:?}"
    );
}

/// The runtime flag the layout card reads follows `enables-window-count-hud`.
#[test]
fn window_count_hud_flag_follows_the_preference() {
    let (session, _config_path, _dir) =
        hud_session("layouts:\n  - tall\nenables-window-count-hud: true\n");
    assert!(
        session.state().policy.window_count_hud,
        "the runtime projection must follow the preference"
    );

    let (session, _config_path, _dir) = hud_session("layouts:\n  - tall\n");
    assert!(
        !session.state().policy.window_count_hud,
        "the count HUD is off by default"
    );
}

/// The managed-window count counts the windows of the active workspace only.
#[test]
fn managed_window_count_ignores_windows_of_other_workspaces() {
    use tessera_core::layout::WindowId;
    use tessera_core::model::Session;

    let mut state = Session::default();
    for (id, workspace) in [(1, 0), (2, 0), (3, 1)] {
        let window = tessera_core::Window::new(
            WindowId::new(id),
            tessera_core::OutputId::new(0),
            tessera_core::WorkspaceId::new(workspace),
        );
        state.windows.insert(window.id(), window);
    }

    assert_eq!(
        state.managed_window_count(),
        2,
        "only the windows of the active workspace are counted"
    );
}

#[test]
fn the_preferences_fakes_expose_exactly_what_they_declare() {
    common::assert_exposes_what_it_declares("HeadlessFactory", &HEADLESS_FACTORY);
}

#[test]
fn a_profile_file_value_stays_on_the_page_and_out_of_the_shared_report() {
    let directory = tempfile::tempdir().expect("a private configuration folder");
    let path = directory.path().join("tessera.yml");
    std::fs::write(
        &path,
        "layouts: [tall]\nprofiles:\n  - name: desk\n    priority: secret-office-wifi\n    when: { outputs: { count-at-least: 1 } }\n    set: { window-margin-size: 4 }\n",
    ).expect("the configuration fixture is written");
    let (session, _) = load_headless_session(path, "en").expect("a headless session");
    let model = preferences_model(&session);
    assert!(
        model
            .debug
            .file_warning_rows()
            .iter()
            .any(|row| row.contains("secret-office-wifi"))
    );
    let warning = model
        .debug
        .file_warnings
        .iter()
        .find(|warning| warning.row.contains("secret-office-wifi"))
        .expect("the page explains the invalid priority");
    assert!(!warning.report_row.contains("secret-office-wifi"));
    assert!(warning.report_row.contains("priority"));
    let report = tessera_ui::debug_summary(
        &model,
        &Localizer::with_locale("en"),
        &tessera_ui::preferences::DebugRuntimeFacts::default(),
    );
    assert!(!report.contains("secret-office-wifi"), "{report}");
    assert!(report.contains("priority"), "{report}");
}
