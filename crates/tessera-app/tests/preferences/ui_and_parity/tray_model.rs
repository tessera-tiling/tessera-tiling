// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu shows the layout of the focused output.
//!
//! The session may let every output keep its own layout
//! (`ArrangementMode::IndependentPerOutput`). The tray menu is a projection of
//! that state: it must show the layout of the output the user is looking at,
//! not the shared one, so the checkmark next to a layout name tells the truth.

#[allow(unused_imports)]
use crate::ui_and_parity::common;

use common::{SCREEN_A, SCREEN_B, output_id, rect, window};
use tessera_app::wiring::{App, Input, Reply, tray_model};
use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, BackendRegistry, OutputInfo, Probe,
    SessionDriver, Snapshot, WindowId,
};
use tessera_core::WorkspaceId;
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::tray::{TrayAction, TrayLayoutPlace};

/// The window that lives on output A.
const WINDOW_A: u64 = 1;
/// The window that lives on output B.
const WINDOW_B: u64 = 2;

const CONFIG: &str = "layouts:\n  - tall\n  - wide\n  - column\n";

/// A snapshot with two outputs, one window on each.
///
/// `active_window` decides which output the session considers focused.
fn snapshot(active_window: Option<u64>) -> Snapshot {
    common::snapshot_with(
        rect(0, 0, 2000, 800),
        active_window.map(WindowId::new),
        vec![
            window(WINDOW_A, SCREEN_A, rect(0, 0, 1000, 800)),
            window(WINDOW_B, SCREEN_B, rect(1000, 0, 1000, 800)),
        ],
        (0..3).map(WorkspaceId::new).collect(),
        vec![
            OutputInfo {
                identity: None,
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                output: SCREEN_A,
                name: "A".into(),
                connector: None,
                frame: Some(rect(0, 0, 1000, 800)),
                primary: true,
                connected: true,
            },
            OutputInfo {
                identity: None,
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                output: SCREEN_B,
                name: "B".into(),
                connector: None,
                frame: Some(rect(1000, 0, 1000, 800)),
                primary: false,
                connected: true,
            },
        ],
    )
}

struct Factory {
    active_window: Option<u64>,
    /// macOS and Windows list none.
    workspaces: bool,
}

impl BackendFactory for Factory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        let operations = common::INTERACTIVE_WINDOW_OPERATIONS.with(BackendOperation::WindowSticky);
        Probe::available(if self.workspaces {
            operations
        } else {
            operations
                .without(BackendOperation::WorkspaceEnumerate)
                .without(BackendOperation::WorkspaceObserve)
        })
    }
    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let windows = snapshot(self.active_window)
            .windows
            .iter()
            .map(|info| info.window)
            .collect::<Vec<_>>();
        let active_window = self.active_window;
        let driver = common::StaticDriver::new(
            move || snapshot(active_window),
            common::OneWorkspace::new(windows, active_window.map(WindowId::new)),
        )
        .sticky();
        Ok(Box::new(if self.workspaces {
            driver
        } else {
            driver.without_workspaces()
        }))
    }
}

/// A session over the two-output fake, with the window `active_window` focused.
fn session(active_window: Option<u64>) -> (App, tempfile::TempDir) {
    session_with(active_window, CONFIG)
}

/// Like [`session`], over the configuration text `config_text`.
fn session_with(active_window: Option<u64>, config_text: &str) -> (App, tempfile::TempDir) {
    session_over(
        Factory {
            active_window,
            workspaces: true,
        },
        config_text,
    )
}

fn session_over(factory: Factory, config_text: &str) -> (App, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, config_text).expect("write configuration");
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(factory));
    let registry = BackendRegistry::new().register(factory);
    let session = App::load_with_registry(config, "en", &registry)
        .expect("load the session")
        .0;
    (session, dir)
}

#[test]
fn the_tray_shows_the_configured_organize_shortcut() {
    use tessera_ui::tray::TrayShortcut;

    // The shipped binding, read from the default configuration.
    let (session, _dir) = session(Some(WINDOW_A));
    assert_eq!(
        tray_model(&session).toggle_shortcut,
        default_toggle_shortcut()
    );

    // A rebound chord is the one shown, not a fixed text.
    let (session, _dir) = session_with(
        Some(WINDOW_A),
        &format!("{CONFIG}toggle-tiling:\n  mod: mod1\n  key: j\n"),
    );
    assert_eq!(
        tray_model(&session).toggle_shortcut,
        TrayShortcut::parse("<Alt><Shift>j")
    );

    // An action the user disabled shows no hint.
    let (session, _dir) = session_with(Some(WINDOW_A), &format!("{CONFIG}toggle-tiling: false\n"));
    assert_eq!(tray_model(&session).toggle_shortcut, None);
}

#[test]
fn the_tray_lists_the_organize_modifiers_control_alt_shift() {
    let (session, _dir) = session(Some(WINDOW_A));
    let model = tray_model(&session);
    let keys = model
        .toggle_shortcut
        .as_ref()
        .expect("a hint")
        .dbusmenu_keys();
    assert_eq!(
        Some(keys),
        default_toggle_shortcut().map(|chord| chord.dbusmenu_keys())
    );
}

/// The shipped organize chord, derived from the default configuration.
fn default_toggle_shortcut() -> Option<tessera_ui::tray::TrayShortcut> {
    let bindings = tessera_config::AppConfig::default()
        .bindings()
        .expect("default bindings");
    let pane = tessera_ui::preferences::ShortcutsPaneModel::from_bindings(&bindings);
    tessera_ui::tray::TrayShortcut::parse(
        pane.command_accelerators
            .get(tessera_core::actions::ids::TOGGLE_TILING)?,
    )
}

/// Lets every output keep its own layout, with `wide` as the shared layout.
fn independent_with_wide(session: &mut App) {
    session
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            LayoutId::Wide,
        )))
        .result
        .map(drop)
        .expect("the shared layout is `wide`");
    session
        .handle(tessera_app::wiring::Input::Command(
            Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        ))
        .result
        .map(drop)
        .expect("the outputs choose their layout independently");
}

#[test]
fn the_tray_shows_the_layout_of_the_focused_output() {
    let (mut session, _dir) = session(Some(WINDOW_A));
    let a = output_id(&session, "A");
    let b = output_id(&session, "B");

    independent_with_wide(&mut session);
    // The focused output (A) leaves the shared layout behind.
    session
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            LayoutId::Column,
        )))
        .result
        .map(drop)
        .expect("A selects `column`");

    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column,
        "the focused output keeps its own layout"
    );
    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide,
        "the other output keeps the shared one"
    );
    assert_eq!(
        session.state().effective(None).layout(),
        LayoutId::Wide,
        "the shared layout is not the focused output's layout"
    );

    let model = tray_model(&session);
    assert_eq!(
        model.active_layout,
        LayoutId::Column,
        "the menu shows the layout of the focused output, not the shared one"
    );
}

#[test]
fn the_tray_follows_the_focus_to_the_other_output() {
    // The window on output B is focused.
    let (mut session, _dir) = session(Some(WINDOW_B));
    let a = output_id(&session, "A");
    let b = output_id(&session, "B");

    independent_with_wide(&mut session);
    session
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            LayoutId::Column,
        )))
        .result
        .map(drop)
        .expect("B selects `column`");

    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(b))].layout(),
        LayoutId::Column,
        "the focused output keeps its own layout"
    );
    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(a))].layout(),
        LayoutId::Wide,
        "the other output keeps the shared one"
    );

    let model = tray_model(&session);
    assert_eq!(
        model.active_layout,
        LayoutId::Column,
        "the menu shows the layout of the focused output"
    );
}

#[test]
fn showing_the_focused_output_leaves_the_shared_layout_alone() {
    let (mut session, _dir) = session(Some(WINDOW_A));
    let a = output_id(&session, "A");

    independent_with_wide(&mut session);
    session
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            LayoutId::Column,
        )))
        .result
        .map(drop)
        .expect("A selects `column`");

    let model = tray_model(&session);
    assert_eq!(model.active_layout, LayoutId::Column);

    assert_eq!(
        session.state().effective(None).layout(),
        LayoutId::Wide,
        "the shared layout is untouched by the projection"
    );
    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column,
        "the focused output keeps its own layout"
    );
}

/// The menu shows the layout of the focused output; the activation still
/// selects the layout of that same output.
#[test]
fn the_tray_activation_still_selects_the_focused_output_layout() {
    let (mut session, _dir) = session(Some(WINDOW_A));
    let a = output_id(&session, "A");
    let b = output_id(&session, "B");

    independent_with_wide(&mut session);

    let outcome = session
        .handle(Input::Tray(TrayAction::SelectLayout(LayoutId::Column)))
        .result
        .expect("the menu activation applies");
    assert!(
        matches!(outcome, Reply::Applied | Reply::Announce(_)),
        "the activation is handled by the session: {outcome:?}"
    );

    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(a))].layout(),
        LayoutId::Column,
        "the activation selects the layout of the focused output"
    );
    assert_eq!(
        session.state().layouts()[&session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide,
        "the activation leaves the other output alone"
    );
    assert_eq!(
        session.state().effective(None).layout(),
        LayoutId::Wide,
        "the activation does not touch the shared layout"
    );
}

#[test]
fn the_tray_shows_the_shared_layout_when_the_outputs_share_it() {
    let (mut session, _dir) = session(Some(WINDOW_A));

    session
        .handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
            LayoutId::Column,
        )))
        .result
        .map(drop)
        .expect("the shared layout is `column`");

    let model = tray_model(&session);
    assert_eq!(
        model.active_layout,
        LayoutId::Column,
        "the shared arrangement keeps showing the shared layout"
    );
}

#[test]
fn the_tray_names_the_primary_output_before_any_focus() {
    for independent in [false, true] {
        let factory = Factory {
            active_window: None,
            workspaces: false,
        };
        let config = format!("{CONFIG}independent-layouts-per-output: {independent}\n");
        let (session, _dir) = session_over(factory, &config);
        assert_eq!(
            tray_model(&session).layout_place,
            Some(TrayLayoutPlace::Monitor("A".into())),
            "independent: {independent}"
        );
    }
}

#[test]
fn the_tray_acts_on_the_primary_output_before_any_focus() {
    let (mut session, _dir) = session(None);
    let a = output_id(&session, "A");
    let b = output_id(&session, "B");

    independent_with_wide(&mut session);
    session
        .handle(Input::Tray(TrayAction::SelectLayout(LayoutId::Column)))
        .result
        .expect("the menu activation applies");

    assert_eq!(tray_model(&session).active_layout, LayoutId::Column);
    let layout = |output| session.state().effective(Some(output)).layout();
    assert_eq!((layout(a), layout(b)), (LayoutId::Column, LayoutId::Wide));
}

#[test]
fn the_tray_fake_exposes_exactly_what_it_declares() {
    assert_eq!(
        tessera_backend_test_support::contract::factory_declaration_mismatches(&Factory {
            active_window: Some(1),
            workspaces: true,
        })
        .expect("the fake opens"),
        Vec::<String>::new()
    );
}

#[test]
fn tray_menu_actions_operate_the_session() {
    let (mut sess, _dir) = session(Some(WINDOW_A));
    assert!(sess.state().policy.tiling_enabled);

    // 1. Toggle Tiling action
    let reply = sess
        .handle(Input::Tray(TrayAction::ToggleTiling))
        .result
        .expect("toggle tiling succeeds");
    assert_eq!(reply, Reply::Applied);
    assert!(!sess.state().policy.tiling_enabled);

    // Toggle back
    let reply = sess
        .handle(Input::Tray(TrayAction::ToggleTiling))
        .result
        .expect("toggle tiling back succeeds");
    assert_eq!(reply, Reply::Applied);
    assert!(sess.state().policy.tiling_enabled);

    // 2. SelectLayout action
    let reply = sess
        .handle(Input::Tray(TrayAction::SelectLayout(LayoutId::Column)))
        .result
        .expect("select layout succeeds");
    assert_eq!(
        reply,
        Reply::Announce(tessera_app::wiring::Announcement::Layout(LayoutId::Column))
    );
    assert_eq!(sess.state().effective(None).layout(), LayoutId::Column);
    // 3. OpenPreferences action
    let reply = sess
        .handle(Input::Tray(TrayAction::OpenPreferences))
        .result
        .expect("open preferences succeeds");
    assert_eq!(reply, Reply::OpenPage(SectionId::Session));

    // 4. ResetLayouts asks first: the layout picked above stays until the prompt's yes.
    let reply = sess
        .handle(Input::Tray(TrayAction::ResetLayouts))
        .result
        .expect("reset layouts asks");
    assert_eq!(reply, Reply::ConfirmResetLayouts);
    assert_eq!(sess.state().effective(None).layout(), LayoutId::Column);

    // 5. Quit action
    let reply = sess
        .handle(Input::Tray(TrayAction::Quit))
        .result
        .expect("quit action succeeds");
    assert_eq!(reply, Reply::Quit);
}

#[test]
fn copy_report_reply_carries_the_report() {
    let (mut sess, _dir) = session(Some(WINDOW_A));

    let reply = sess
        .handle(Input::Tray(TrayAction::CopyReport))
        .result
        .expect("copy report succeeds");

    let Reply::CopyReport(report) = reply else {
        panic!("the tray asks the caller to copy, got {reply:?}");
    };
    // The same text the Debug page copies, in the session's language, with the
    // runtime facts the session was built with (not the process's).
    let model = tessera_app::wiring::preferences_model(&sess);
    let facts = tessera_app::platform::host_facts()
        .iter()
        .filter(|fact| fact.paste_safe)
        .fold(model.debug.runtime.clone(), |facts, fact| {
            facts.with_host_fact(fact.key, &fact.value)
        })
        .with_ui_choice(model.debug.ui_provider.as_ref());
    let expected = tessera_ui::debug_summary(&model, sess.localizer(), &facts);
    assert_eq!(report, expected, "the tray copies the Debug page report");
}

/// The report states the session's environment even when the process differs:
/// an Xwayland session with `XDG_SESSION_TYPE` unset is `wayland`.
#[test]
fn copy_report_states_the_session_environment_not_the_process_one() {
    use tessera_app::platform::SessionEnvironment;
    let (mut sess, _dir) = session(Some(WINDOW_A));
    sess.bind_ui(tessera_app::wiring::UiBinding {
        environment: SessionEnvironment {
            desktop: Some("SESSIONDESK".to_owned()),
            session_type: None,
            display: Some(":77".to_owned()),
            wayland_display: Some("wayland-77".to_owned()),
            qt_platform: None,
        },
        ..tessera_app::wiring::UiBinding::new(tessera_ui::Design::Gnome)
    });

    let Reply::CopyReport(report) = sess
        .handle(Input::Tray(TrayAction::CopyReport))
        .result
        .expect("copy report succeeds")
    else {
        panic!("the tray asks the caller to copy");
    };

    let model = tessera_app::wiring::preferences_model(&sess);
    let facts = tessera_app::platform::host_facts()
        .iter()
        .filter(|fact| fact.paste_safe)
        .fold(
            tessera_ui::preferences::DebugRuntimeFacts::new(
                Some(":77"),
                Some("wayland"),
                Some("SESSIONDESK"),
            ),
            |facts, fact| facts.with_host_fact(fact.key, &fact.value),
        )
        .with_ui_choice(model.debug.ui_provider.as_ref());
    assert_eq!(
        report,
        tessera_ui::debug_summary(&model, sess.localizer(), &facts)
    );
}

#[test]
fn reevaluate_routes_to_the_reevaluate_windows_action() {
    let (mut sess, _dir) = session(Some(WINDOW_A));
    let reply = sess
        .handle(Input::Tray(TrayAction::Reevaluate))
        .result
        .expect("reevaluate succeeds");
    assert_eq!(reply, Reply::Applied);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn relaunch_from_the_tray_raises_the_relaunch_flag() {
    let (mut sess, _dir) = session(Some(WINDOW_A));
    assert!(!sess.relaunch_requested());
    let reply = sess
        .handle(Input::Tray(TrayAction::Relaunch))
        .result
        .expect("relaunch succeeds");
    assert_eq!(reply, Reply::Applied);
    assert!(sess.relaunch_requested());
}

#[test]
fn the_tray_opens_the_requested_page() {
    let (mut sess, _dir) = session(Some(WINDOW_A));
    let reply = sess
        .handle(Input::Tray(TrayAction::OpenPage(SectionId::About)))
        .result
        .expect("opening a page succeeds");
    assert_eq!(reply, Reply::OpenPage(SectionId::About));
}

#[test]
fn preferences_in_the_tray_opens_the_page_the_model_names() {
    let (mut sess, _dir) = session(Some(WINDOW_A));
    let reply = sess
        .handle(Input::Tray(TrayAction::OpenPreferences))
        .result
        .expect("open preferences succeeds");
    assert_eq!(reply, Reply::OpenPage(SectionId::Session));
}
