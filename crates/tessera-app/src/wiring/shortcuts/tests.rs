// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::{IsolatedFactory, Script, scripted_session};
use std::time::Instant;

#[test]
fn a_shortcut_config_failure_is_worded_by_the_catalog() {
    let error = shortcut_change_error(ShortcutError::Config(tessera_config::ConfigError::Read {
        path: "/tmp/tessera.yaml".into(),
        source: std::io::Error::other("disk"),
    }));
    let text = error.render(&tessera_i18n::Localizer::with_locale("pt-BR"));
    assert!(
        text.contains("não foi possível ler o arquivo de configuração"),
        "{text}"
    );
    assert!(!text.contains("cannot read"), "{text}");
}

/// A holder with a number (`focus-screen-1`) is named with it; the bare
/// catalog name needs an argument and aborted the daemon.
#[test]
fn a_chord_held_by_an_indexed_command_names_it_with_its_number() {
    for locale in ["en", "pt-BR"] {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let error = shortcut_change_error(ShortcutError::DuplicateChord {
            command: "focus-screen-1".to_owned(),
        });
        let holder = tessera_ui::preferences::command_label("focus-screen-1", &localizer);
        assert!(holder.contains('1'), "{locale}: {holder}");
        let text = error.render(&localizer);
        assert!(text.contains(&holder), "{locale}: {text}");
    }
}

#[test]
fn non_applied_hotkey_registration_results_become_errors() {
    let partial = OperationResult::Partial {
        observed: None::<tessera_backend::HotkeyRegisterOutcome>,
        detail: tessera_backend::DiagnosticCode::IncompleteObservation,
    };
    let denied = OperationResult::Denied {
        reason: tessera_backend::DiagnosticCode::PermissionRequired,
    };
    let pending: OperationResult<tessera_backend::HotkeyRegisterOutcome> =
        OperationResult::PendingConfirmation {
            operation_id: tessera_backend::OperationId(7),
            deadline: Instant::now(),
        };

    let localizer = tessera_i18n::Localizer::with_locale("en");
    // Pinned to the catalog ids: recomputing the production mapping here
    // would pass even if it mapped the code to the wrong key.
    for (result, message_id, detail_fragment) in [
        (
            &partial,
            "error-app-operation-incomplete-observation",
            "incomplete-observation",
        ),
        (
            &denied,
            "error-app-operation-permission-required",
            "permission-required",
        ),
    ] {
        let error = shortcut_operation_error("register", result);
        assert_eq!(error.message_id().as_str(), message_id);
        let cause = error
            .render_cause(&localizer)
            .expect("the refusal has a structured cause");
        assert!(cause.contains(detail_fragment), "{cause}");
    }

    let error = shortcut_operation_error("register", &pending);
    assert_eq!(
        error.message_id(),
        message_ids::OPERATION_CONFIRMATION_TIMEOUT
    );
    let cause = error
        .render_cause(&localizer)
        .expect("the refusal has a structured cause");
    assert!(cause.contains("op-7"), "{cause}");
}

/// A registration in flight is not a failure for the user. The change is
/// kept, and the tick reports the collisions when the backend confirms.
#[test]
fn a_pending_registration_is_confirmed_by_the_tick() {
    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));

    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let mut session = scripted_session(path, &FACTORY);

    let binding = session
        .configured_shortcuts()
        .expect("bindings")
        .into_iter()
        .next()
        .expect("the default configuration has a shortcut");
    let collision = BindingCollision {
        binding,
        owner: tessera_backend::BindingOwner::Occupied {
            owner: Some("xfce-test".to_owned()),
        },
    };
    *SCRIPT.shortcut_pending.lock().unwrap() = Some(vec![collision.clone()]);

    let collisions = session
        .register_shortcuts()
        .expect("a pending registration is not a failure");
    assert!(
        session.shortcuts.pending && collisions.is_empty(),
        "the collisions arrive with the confirmation, got {collisions:?}"
    );

    session
        .handle(crate::wiring::Input::Tick)
        .result
        .expect("the tick reports the confirmation");

    assert_eq!(
        session.shortcuts.registration.as_deref(),
        Some([collision].as_slice()),
        "the confirmed collision reaches the session"
    );
    assert!(!session.shortcuts.pending);
}

#[cfg(target_os = "macos")]
type MockMacFactory =
    tessera_backend_macos::MacOsAxFactory<tessera_backend_macos::mock::MockAxClient>;

/// One factory per trust state, built once: the registry wants a `'static` factory.
#[cfg(target_os = "macos")]
fn mock_mac_factory(trusted: bool) -> &'static MockMacFactory {
    use std::sync::{Arc, LazyLock};
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::mock::MockAxClient;
    static TRUSTED: LazyLock<MockMacFactory> =
        LazyLock::new(|| MacOsAxFactory::new(Arc::new(MockAxClient::new())));
    static UNTRUSTED: LazyLock<MockMacFactory> = LazyLock::new(|| {
        let client = MockAxClient::new();
        client.set_trusted(false);
        MacOsAxFactory::new(Arc::new(client))
    });
    if trusted { &TRUSTED } else { &UNTRUSTED }
}

/// A macOS session (mock Accessibility client) over a config with the default bindings.
#[cfg(target_os = "macos")]
fn macos_session(
    trusted: bool,
) -> (
    tempfile::TempDir,
    std::sync::Arc<tessera_backend_macos::mock::MockAxClient>,
    App,
) {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let factory = mock_mac_factory(trusted);
    let registry = BackendRegistry::new().register(factory);
    let session = App::load_with_registry(path, "en", &registry)
        .expect("macOS session over the mock client")
        .0;
    (dir, factory.client().clone(), session)
}

#[cfg(target_os = "macos")]
fn throws(binding: &KeyBinding) -> bool {
    matches!(
        binding.action,
        ShortcutAction::ThrowToWorkspace(_)
            | ShortcutAction::ThrowToWorkspacePrevious
            | ShortcutAction::ThrowToWorkspaceNext
    )
}

/// macOS has no workspace topology: the throw chords are never grabbed, and the
/// Shortcuts page leaves their rows off instead of showing a key that does nothing.
#[cfg(target_os = "macos")]
#[test]
fn macos_leaves_the_throw_chords_unregistered_and_reports_them() {
    let (_dir, client, session) = macos_session(true);
    let registered = session.configured_shortcuts().expect("bindings");
    assert!(!registered.is_empty());
    assert!(registered.iter().all(|binding| !throws(binding)));
    let unsupported: Vec<_> = session
        .parsed_shortcuts()
        .expect("bindings")
        .into_iter()
        .filter(|binding| !session.backend_performs(binding.action))
        .collect();
    assert!(unsupported.iter().any(throws));
    assert!(
        unsupported
            .iter()
            .all(|binding| throws(binding) || binding.action == ShortcutAction::RelaunchController)
    );

    // The numbered throw family has no row on the Shortcuts page, so there is nothing to
    // list there; the preferences model must still build.
    let _ = preferences_model(&session);
    // Carbon holds only chords of actions the backend performs.
    assert!(client.live_hotkeys().len() <= registered.len());
}

/// The AppKit provider offers relaunch, so its default chord (`mod2+z`)
/// is grabbed and not reported as unsupported.
#[cfg(target_os = "macos")]
#[test]
fn macos_registers_the_relaunch_chord() {
    let (_dir, _client, session) = macos_session(true);
    let relaunch = |binding: &KeyBinding| binding.action == ShortcutAction::RelaunchController;
    assert!(
        session
            .parsed_shortcuts()
            .expect("bindings")
            .iter()
            .any(relaunch),
        "the default configuration binds relaunch-controller"
    );
    let registered = session.configured_shortcuts().expect("bindings");
    assert!(registered.iter().any(relaunch));
    assert!(session.backend_performs(ShortcutAction::RelaunchController));
}

/// Without the Accessibility grant a fired shortcut is answered, not executed.
#[cfg(target_os = "macos")]
#[test]
fn a_missing_accessibility_grant_is_visible_to_the_shortcut_path() {
    let (_dir, _client, trusted) = macos_session(true);
    assert!(!trusted.accessibility_withheld());
    let (_dir, _client, untrusted) = macos_session(false);
    assert!(untrusted.accessibility_withheld());
}

/// A chord naming a modifier group the config never defined, whether the chord fails
/// to parse or parses to an undefined group, is refused with the same catalog detail.
#[cfg(target_os = "macos")]
#[test]
fn an_undefined_modifier_group_is_refused_the_same_way_on_both_paths() {
    let detail = |binding: &str| {
        let dir = tempfile::tempdir().expect("temporary config tree");
        let path = dir.path().join("tessera.yml");
        std::fs::write(
            &path,
            format!("layouts:\n  - tall\ncycle-layout:\n  mod: {binding}\n  key: h\n"),
        )
        .unwrap();
        let registry = BackendRegistry::new().register(mock_mac_factory(true));
        let session = App::load_with_registry(path, "en", &registry)
            .expect("macOS session over the mock client")
            .0;
        session
            .parsed_shortcuts()
            .expect_err("the undefined modifier group is refused")
            .render_cause(&tessera_i18n::Localizer::with_locale("en"))
            .expect("the refusal has a structured cause")
            .to_owned()
    };
    let unparsable = detail("mod9");
    let undefined = detail("mod3");
    assert!(unparsable.contains("mod9"), "{unparsable}");
    assert!(undefined.contains("mod3"), "{undefined}");
    assert_eq!(
        unparsable.replace("mod9", "X"),
        undefined.replace("mod3", "X")
    );
}

/// A press without the Accessibility grant is answered with one notice naming it
/// and the System Settings path; the next presses show none.
#[cfg(target_os = "macos")]
#[test]
fn a_shortcut_press_without_the_grant_is_explained_once() {
    use std::sync::Arc;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::mock::MockAxClient;

    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n - tall\n").unwrap();
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    // One factory for this test alone: pressing a shared mock's chord could reach
    // another test's session.
    let factory: &'static MockMacFactory = Box::leak(Box::new(MacOsAxFactory::new(client.clone())));
    let registry = BackendRegistry::new().register(factory);
    let mut session = App::load_with_registry(path, "en", &registry)
        .expect("macOS session over mock client")
        .0;

    // The controller start grabs the chords; without it nothing is pressed.
    let marker = dir.path().join("first-arrangement-notice");
    std::fs::write(&marker, []).unwrap();
    let _ = session.handle(crate::wiring::Input::Start);

    let (slash, modifiers) = client
        .live_hotkeys()
        .into_iter()
        .find(|(code, _)| *code == 0x2c)
        .expect("the shortcut guide is available before the grant");
    assert!(client.press_hotkey(slash, modifiers));
    let tick = session.handle(crate::wiring::Input::Tick);
    tick.result.unwrap();
    assert!(session.panel_requested());
    assert!(marker.exists());
    assert!(
        tick.feedback
            .iter()
            .all(|n| !n.text.contains("Accessibility"))
    );
    let press = |session: &mut App| {
        let (key_code, modifiers) = client
            .live_hotkeys()
            .into_iter()
            .find(|(code, _)| *code != slash)
            .expect("the default configuration grabs a chord");
        assert!(
            client.press_hotkey(key_code, modifiers),
            "the chord is live"
        );
        let handled = session.handle(crate::wiring::Input::Tick);
        handled.result.expect("the tick runs");
        handled
            .feedback
            .into_iter()
            .filter(|notice| notice.text.contains("Accessibility"))
            .collect::<Vec<_>>()
    };

    let first = press(&mut session);
    assert!(!session.panel_requested());
    assert_eq!(first.len(), 1, "the first press answers with one notice");
    assert!(
        first[0].text.contains("Tessera needs Accessibility"),
        "the notice names the missing permission: {}",
        first[0].text
    );
    assert!(
        first[0].text.contains(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        ),
        "the notice carries the System Settings path: {}",
        first[0].text
    );

    let second = press(&mut session);
    assert!(second.is_empty(), "the second press shows none");
}

/// A grant ends the denied condition and arms the notice for the next denial.
#[cfg(target_os = "macos")]
#[test]
fn a_grant_arms_the_shortcut_accessibility_notice_again() {
    let (_dir, _client, mut session) = macos_session(true);
    assert!(!session.accessibility_withheld());
    session.shortcuts.accessibility_notice_shown = true;
    assert!(
        session.shortcut_needs_accessibility_notice().is_none(),
        "a grant shows nothing"
    );
    assert!(
        !session.shortcuts.accessibility_notice_shown,
        "the grant arms the notice for the next denial"
    );
}

/// The health card already asks for the permission: the start adds no notice of refused shortcuts
/// or of a failed first arrangement.
#[cfg(target_os = "macos")]
#[test]
fn problem_notice_does_not_repeat_a_missing_permission() {
    let clock = tessera_backend_test_support::FakeClock::new();
    let (_dir, _client, mut session) = macos_session(false);
    session.set_clock(Box::new(clock.clone()));
    let mut told = session.handle(crate::wiring::Input::Start).feedback;
    for _ in 0..4 {
        clock.advance(std::time::Duration::from_secs(1));
        told.extend(session.handle(crate::wiring::Input::Tick).feedback);
    }
    assert!(told.iter().all(|notice| !notice.unasked), "{told:?}");
    assert!(session.problems.first_failure.is_none());
}

#[test]
fn first_arrangement_waits_for_registration_and_survives_restart() {
    use crate::wiring::Input;
    use tessera_backend::WindowInfo;
    use tessera_core::{WorkspaceId, geometry::Rect, layout::WindowId};
    for refused in [true, false] {
        let script: &'static Script = Box::leak(Box::default());
        let factory = Box::leak(Box::new(IsolatedFactory(Some(script))));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, "layouts: [tall]\n").unwrap();
        let marker = dir.path().join("first-arrangement-notice");
        std::fs::write(&marker, []).unwrap();
        let start = || scripted_session(path.clone(), factory);
        let mut first = start();
        first.handle(Input::Start).result.unwrap();
        first.handle(Input::Tick).result.unwrap();
        assert!(marker.exists());
        drop(first);
        let frame = Rect::new(0, 0, 500, 700).unwrap();
        script.windows.lock().unwrap().push(WindowInfo {
            window: WindowId::new(1),
            frame,
            client: frame,
            extents: Some(tessera_backend::FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: WorkspaceId::new(0).into(),
            output: None,
        });
        let mut second = start();
        let binding = second
            .configured_shortcuts()
            .unwrap()
            .into_iter()
            .find(|b| b.action.as_str() == "show-shortcuts")
            .unwrap();
        let collision = BindingCollision {
            binding,
            owner: tessera_backend::BindingOwner::Occupied { owner: None },
        };
        *script.shortcut_pending.lock().unwrap() =
            Some(if refused { vec![collision] } else { vec![] });
        second.handle(Input::Start).result.unwrap();
        assert!(second.shortcuts.pending);
        assert!(marker.exists());
        second.state.presentation_mode = true;
        let notices = |app: &mut App| {
            let tick = app.handle(Input::Tick);
            tick.result.unwrap();
            tick.feedback
                .iter()
                .filter(|n| n.text.contains("Your windows are arranged"))
                .inspect(|n| {
                    assert!(
                        n.actions.is_some()
                            || n.text.contains("Stop arranging and put windows back")
                    )
                })
                .count()
        };
        assert_eq!(notices(&mut second), 0);
        assert!(!second.shortcuts.pending);
        assert!(marker.exists());
        second.state.presentation_mode = false;
        assert_eq!(notices(&mut second), 1);
        assert!(!marker.exists());
        drop(second);
        let mut third = start();
        third.handle(Input::Start).result.unwrap();
        assert_eq!(notices(&mut third), 0);
    }
}

/// An update brings a new default for keys that the user already gave to another command.
#[test]
fn an_update_leaves_the_key_of_the_user_with_its_command() {
    struct Keys;
    impl tessera_backend::facets::ProtocolKeymap for Keys {
        type Slot = String;
        fn is_printable_key(&self, _: &str) -> bool {
            false
        }
        fn resolve(
            &self,
            chord: &tessera_backend::facets::KeyChord,
        ) -> Result<String, tessera_backend::facets::UnresolvedReason> {
            Ok(format!("{chord:?}"))
        }
    }
    let mut lost = Vec::new();
    for command in ["cycle-layout", "swap-main", "toggle-float", "toggle-tiling"] {
        let (_dir, session) = crate::wiring::session_helpers::session_with_config(&format!(
            "{command}:\n  mod: mod1\n  key: \"/\"\n"
        ));
        let bindings = session.configured_shortcuts().unwrap();
        let plan = tessera_backend::facets::plan_shortcut_registration(&Keys, &bindings);
        if let Some(refused) = plan
            .collisions
            .iter()
            .find(|c| c.collision.binding.action.as_str() == command)
        {
            lost.push(format!("{command}: {:?}", refused.collision.owner));
        }
        // The Shortcuts page shows the new command without a key.
        let shown =
            tessera_ui::PreferencesModel::from_config(session.config(), session.localizer())
                .shortcuts;
        assert_eq!(shown.command_accelerators["show-shortcuts"], "");
        assert_ne!(shown.command_accelerators[command], "");
    }
    assert_eq!(lost, Vec::<String>::new(), "keys the update took away");
}

/// The shortcut that wakes a compositor script shows the layout and changes no window; a user who
/// has taken it away has none.
#[test]
fn the_harmless_shortcut_is_the_one_that_shows_the_layout() {
    let mut config = AppConfig::default();
    let chord = App::harmless_shortcut(&config).expect("the default binds it");
    assert_eq!(chord.key, "i");

    let mut bindings = config.bindings().expect("bindings");
    bindings.commands.insert(
        "display-current-layout".to_owned(),
        tessera_settings::shortcuts::CommandBinding::Disabled,
    );
    config.set_bindings(&bindings).expect("bindings");
    assert!(App::harmless_shortcut(&config).is_none());
}
