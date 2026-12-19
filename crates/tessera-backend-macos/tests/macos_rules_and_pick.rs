// SPDX-License-Identifier: GPL-3.0-or-later
//! What the macOS session tells the rules about an app, what the inspection reports, and the
//! pick by click, over the mock Accessibility client.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_backend::WindowId;
use tessera_backend::WindowMetadata;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::{CANCEL_GRACE, PickButton, PickInput};
use tessera_backend::registry::{BackendError, BackendEvent, SessionDriver};
use tessera_backend::timing::PICK_TIMEOUT;
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_macos::MacOsAxSession;
use tessera_backend_macos::adapter::{MacOsFeatures, macos_supported_operations};
use tessera_backend_macos::client::{AxClient, AxWindowKind, AxWindowSnapshot, PickSink};
use tessera_backend_macos::error::AxError;
use tessera_backend_macos::mock::{MockAxClient, ax_window};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;
use tessera_core::rules::{UnmanagedReason, WindowRuleSet};

fn calculator(id: u64) -> AxWindowSnapshot {
    AxWindowSnapshot {
        pid: Some(4242),
        app_id: "com.apple.calculator".to_owned(),
        executable: "Calculator".to_owned(),
        app_name: "Calculadora".to_owned(),
        title: "Calculadora".to_owned(),
        frame: Rect::new(10, 10, 400, 300).expect("rect"),
        ..ax_window(id)
    }
}

fn session_with(windows: Vec<AxWindowSnapshot>) -> MacOsAxSession<MockAxClient> {
    let client = MockAxClient::with_pick();
    for window in windows {
        client.add_window(window);
    }
    MacOsAxSession::new(Arc::new(client))
}

/// A rule names an app as the user knows it: the metadata carries all three names.
#[test]
fn the_metadata_carries_the_bundle_id_the_executable_and_the_localized_name() {
    let session = session_with(vec![calculator(1)]);
    session.snapshot().expect("snapshot");

    let metadata = session
        .window_metadata(WindowId::new(1), None)
        .expect("metadata")
        .expect("listed");

    assert_eq!(metadata.class, "com.apple.calculator");
    assert_eq!(metadata.instance, "Calculator");
    assert_eq!(metadata.app_names, ["Calculadora"]);
}

/// `debug windows` and the open-window list read the same names, and a minimized window is
/// managed: it carries no `unmanaged_reason`, as on X11 (managed exactly when there is none).
#[test]
fn the_inspection_names_the_app_and_keeps_a_minimized_window_managed() {
    let mut minimized = calculator(2);
    minimized.minimized = true;
    let mut dialog = calculator(3);
    dialog.kind = AxWindowKind::Dialog;
    let session = session_with(vec![calculator(1), minimized, dialog]);
    let inspection = session.inspection().expect("inspection");
    let rules = WindowRuleSet::default();

    let managed = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("managed");
    let mut ids: Vec<u64> = managed.iter().map(|w| w.id).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        [1, 2],
        "the dialog is left out, the minimized window is not"
    );
    assert!(
        managed
            .iter()
            .all(|w| w.is_managed && w.unmanaged_reason.is_none())
    );
    assert!(managed.iter().all(|w| w.app_name == "com.apple.calculator"));
    assert!(
        managed
            .iter()
            .all(|w| w.application_instance == "Calculator")
    );

    let all = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("all");
    let dialog = all.iter().find(|w| w.id == 3).expect("the dialog");
    assert!(!dialog.is_managed);
    assert_eq!(dialog.unmanaged_reason, Some(UnmanagedReason::Transient));

    let apps = inspection
        .apps(InspectionScope::ManagedOnly, &rules)
        .expect("apps");
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].id, "com.apple.calculator");
    assert_eq!(apps[0].name, "Calculadora");
    assert_eq!(apps[0].window_count, 2);
}

/// Without the Accessibility grant every app answers `AXWindows` with "API disabled" (the
/// installed app after a reinstall, while a terminal-run CLI keeps its own grant). The
/// inspection says so; an empty list would read as a desktop with no windows.
#[test]
fn an_untrusted_inspection_asks_for_the_permission_instead_of_listing_nothing() {
    let client = Arc::new(MockAxClient::with_pick());
    client.add_window(calculator(1));
    client.set_trusted(false);
    let session = MacOsAxSession::new(client);
    let inspection = session.inspection().expect("inspection");
    let rules = WindowRuleSet::default();

    for error in [
        inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect_err("windows"),
        inspection
            .apps(InspectionScope::All, &rules)
            .expect_err("apps"),
    ] {
        assert!(
            matches!(
                error,
                BackendError::PermissionRequired {
                    operation: BackendOperation::WindowInspect
                }
            ),
            "{error:?}"
        );
    }
}

/// macOS reports `AXDialog` as the subrole of a minimized window and of every window of a
/// hidden app (⌘M, ⌘H). Such a window is still the app's document window: it stays managed
/// and floats while it is off screen, it is not a dialog.
#[test]
fn a_minimized_or_hidden_window_reported_as_a_dialog_stays_managed() {
    let mut off_screen = calculator(1);
    off_screen.minimized = true;
    off_screen.kind = AxWindowKind::Dialog;
    let session = session_with(vec![off_screen]);
    let inspection = session.inspection().expect("inspection");

    let all = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .expect("all");

    assert_eq!(all.len(), 1);
    assert!(all[0].is_managed, "{:?}", all[0].unmanaged_reason);
    assert_eq!(all[0].unmanaged_reason, None);
    assert_eq!(
        all[0].placement,
        tessera_core::rules::WindowPlacementClass::Minimized
    );
}

/// A dialog off screen uses core off-screen semantics instead of a platform exception.
#[test]
fn a_dialog_off_screen_uses_the_core_effective_kind() {
    let core_dialog = tessera_core::rules::WindowKind::Dialog;
    let traits = tessera_core::rules::WindowTraits {
        off_screen: true,
        ..tessera_core::rules::WindowTraits::default()
    };
    assert_eq!(
        AxWindowKind::Dialog.verdict(traits),
        tessera_core::rules::managed_verdict(core_dialog, traits)
    );
}

/// A rule `Calculator` or `Calculadora` floats the window through the inspection, the same
/// evaluation the controller runs.
#[test]
fn a_rule_by_executable_or_localized_name_floats_the_window() {
    let mut big = calculator(1);
    big.frame = Rect::new(0, 0, 1200, 900).expect("rect");
    let session = session_with(vec![big]);
    let inspection = session.inspection().expect("inspection");
    for name in ["Calculator", "Calculadora", "com.apple.calculator"] {
        let rules = WindowRuleSet {
            floating_rules: vec![tessera_core::rules::WindowRule::new(name)],
            floating_is_blacklist: true,
            ..WindowRuleSet::default()
        };
        let windows = inspection
            .windows(
                InspectionRequest {
                    scope: InspectionScope::ManagedOnly,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect("windows");
        assert_eq!(
            windows[0].placement,
            tessera_core::rules::WindowPlacementClass::Floating,
            "{name} floats the Calculator window"
        );
    }
    let other = WindowRuleSet {
        floating_rules: vec![tessera_core::rules::WindowRule::new("Safari")],
        floating_is_blacklist: true,
        ..WindowRuleSet::default()
    };
    let windows = inspection
        .windows(
            InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            &other,
        )
        .expect("windows");
    assert_eq!(
        windows[0].placement,
        tessera_core::rules::WindowPlacementClass::Tiled,
        "another app name leaves it tiled"
    );
}

fn picks(session: &MacOsAxSession<MockAxClient>) -> Vec<BackendEvent> {
    session
        .events()
        .expect("events")
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                BackendEvent::WindowPicked { .. } | BackendEvent::PickCancelled
            )
        })
        .collect()
}

#[test]
fn a_click_ends_the_pick_with_the_window_and_a_cancel_ends_it_without_one() {
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::new(client.clone());
    let picker = session
        .picker()
        .expect("a trusted client with an overlay picks");

    picker.begin_pick().expect("begin");
    picker.begin_pick().expect("a second begin changes nothing");
    assert!(client.end_pick(Some(WindowId::new(9))));
    assert_eq!(
        picks(&session),
        [BackendEvent::WindowPicked {
            window: WindowId::new(9)
        }]
    );

    picker.begin_pick().expect("begin again");
    picker.cancel_pick().expect("cancel");
    assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
    picker
        .cancel_pick()
        .expect("an idle cancel changes nothing");
    assert!(picks(&session).is_empty());
}

fn recording_sink() -> (PickSink, Arc<Mutex<Vec<Option<WindowId>>>>) {
    let ends = Arc::new(Mutex::new(Vec::new()));
    let sink_ends = ends.clone();
    let sink: PickSink = Arc::new(move |window| sink_ends.lock().expect("ends").push(window));
    (sink, ends)
}

/// A second `begin_pick` while a pick runs is refused: the client never keeps a sink it will
/// not end, and the pick that runs still ends once, on its own sink.
#[test]
fn a_second_begin_on_the_client_is_refused_and_leaves_the_running_pick_alone() {
    let client = MockAxClient::with_pick();
    let (first, first_ends) = recording_sink();
    let (second, second_ends) = recording_sink();

    client.begin_pick(first).expect("begin");
    assert_eq!(client.begin_pick(second), Err(AxError::Failure));
    assert!(client.end_pick(Some(WindowId::new(9))));

    assert_eq!(*first_ends.lock().expect("ends"), [Some(WindowId::new(9))]);
    assert!(second_ends.lock().expect("ends").is_empty());
}

/// A session whose client already runs a pick for another session is refused, not left to
/// wait on a click that never reaches it: it can pick once the running pick ended.
#[test]
fn a_session_refused_a_pick_is_free_to_pick_once_the_running_one_ends() {
    let client = Arc::new(MockAxClient::with_pick());
    let running = MacOsAxSession::new(client.clone());
    let refused = MacOsAxSession::new(client.clone());
    running
        .picker()
        .expect("picker")
        .begin_pick()
        .expect("begin");
    let picker = refused.picker().expect("picker");

    assert!(picker.begin_pick().is_err(), "another pick runs");
    assert!(client.end_pick(Some(WindowId::new(9))));
    assert_eq!(
        picks(&running),
        [BackendEvent::WindowPicked {
            window: WindowId::new(9)
        }]
    );
    assert!(picks(&refused).is_empty());

    picker
        .begin_pick()
        .expect("the refusal left no pick behind");
    assert!(client.end_pick(Some(WindowId::new(7))));
    assert_eq!(
        picks(&refused),
        [BackendEvent::WindowPicked {
            window: WindowId::new(7)
        }]
    );
}

#[test]
fn a_click_ends_on_the_release_and_never_before() {
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::new(client.clone());
    let picker = session.picker().expect("picker");
    picker.begin_pick().expect("begin");

    assert!(!client.pick_input(PickInput::ButtonDown(PickButton::Left), None));
    assert!(picks(&session).is_empty(), "the press does not end it");
    assert!(client.pick_input(
        PickInput::ButtonUp(PickButton::Left, (1, 2)),
        Some(WindowId::new(9))
    ));
    assert_eq!(
        picks(&session),
        [BackendEvent::WindowPicked {
            window: WindowId::new(9)
        }]
    );
}

#[test]
fn a_cancel_with_a_button_down_waits_for_the_release_and_never_clicks() {
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::new(client.clone());
    let picker = session.picker().expect("picker");
    picker.begin_pick().expect("begin");

    client.pick_input(PickInput::ButtonDown(PickButton::Left), None);
    picker.cancel_pick().expect("cancel");
    assert!(picks(&session).is_empty(), "the pick waits for the release");
    assert!(client.pick_input(
        PickInput::ButtonUp(PickButton::Left, (1, 2)),
        Some(WindowId::new(9))
    ));
    assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
}

#[test]
fn a_release_that_never_comes_ends_the_cancel_after_the_grace() {
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::new(client.clone());
    session
        .picker()
        .expect("picker")
        .begin_pick()
        .expect("begin");

    let start = Instant::now();
    client.pick_input(PickInput::ButtonDown(PickButton::Left), None);
    assert!(!client.cancel_pick_at(start));
    assert!(!client.cancel_pick_at(start + CANCEL_GRACE / 2));
    assert!(client.cancel_pick_at(start + CANCEL_GRACE));
    assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
}

#[test]
fn another_button_and_escape_end_the_pick_on_none() {
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::new(client.clone());
    let picker = session.picker().expect("picker");

    picker.begin_pick().expect("begin");
    assert!(!client.pick_input(PickInput::ButtonDown(PickButton::Other), None));
    assert!(client.pick_input(PickInput::ButtonUp(PickButton::Other, (0, 0)), None));
    assert_eq!(picks(&session), [BackendEvent::PickCancelled]);

    picker.begin_pick().expect("begin again");
    assert!(client.pick_input(PickInput::Escape, None));
    assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
}

#[test]
fn an_unanswered_pick_gives_up_at_its_deadline() {
    let clock = Arc::new(FakeClock::new());
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::with_clock(client, clock.clone());
    session
        .picker()
        .expect("picker")
        .begin_pick()
        .expect("begin");

    clock.advance(PICK_TIMEOUT - Duration::from_secs(1));
    assert!(picks(&session).is_empty(), "still waiting");
    clock.advance(Duration::from_secs(2));
    assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
}

/// Without the Accessibility grant, or on a client with no overlay, the pick is reported as
/// unsupported or refused, never as a pick no click can end.
#[test]
fn the_pick_is_honestly_unavailable_without_trust_or_an_overlay() {
    let untrusted = MockAxClient::with_pick();
    untrusted.set_trusted(false);
    assert!(MacOsAxSession::new(Arc::new(untrusted)).picker().is_none());

    let none = MacOsAxSession::new(Arc::new(MockAxClient::new()));
    assert!(
        none.picker().is_none(),
        "the mock has no overlay by default"
    );

    let features = |trusted, pick| MacOsFeatures {
        trusted,
        observes: false,
        hotkeys: false,
        pick,
        pointer: false,
    };
    assert!(
        macos_supported_operations(features(true, true)).contains(BackendOperation::WindowPick)
    );
    assert!(
        !macos_supported_operations(features(false, true)).contains(BackendOperation::WindowPick)
    );
    assert!(
        !macos_supported_operations(features(true, false)).contains(BackendOperation::WindowPick)
    );
}

#[test]
fn each_feature_flag_gates_only_its_own_operations() {
    for bits in 0..32u8 {
        let features = MacOsFeatures {
            trusted: bits & 1 != 0,
            observes: bits & 2 != 0,
            hotkeys: bits & 4 != 0,
            pick: bits & 8 != 0,
            pointer: bits & 16 != 0,
        };
        let ops = macos_supported_operations(features);
        let has = |op| ops.contains(op);
        assert_eq!(has(BackendOperation::OutputObserve), features.observes);
        assert_eq!(
            has(BackendOperation::GlobalHotkeyRegister),
            features.hotkeys
        );
        assert_eq!(has(BackendOperation::WindowMove), features.trusted);
        assert_eq!(
            has(BackendOperation::WindowPick),
            features.trusted && features.pick
        );
        assert!(has(BackendOperation::WindowEnumerate));
    }
}

#[test]
fn a_pick_the_grant_withdrew_is_refused_as_permission_required() {
    let client = Arc::new(MockAxClient::with_pick());
    let session = MacOsAxSession::new(client.clone());
    let picker = session.picker().expect("picker");
    client.set_trusted(false);

    assert!(matches!(
        picker.begin_pick(),
        Err(BackendError::PermissionRequired { .. })
    ));
}

#[test]
fn metadata_names_do_not_leak_between_windows_of_other_apps() {
    let mut safari = calculator(2);
    safari.app_id = "com.apple.Safari".to_owned();
    safari.executable = "Safari".to_owned();
    safari.app_name = "Safari".to_owned();
    let session = session_with(vec![calculator(1), safari]);
    session.snapshot().expect("snapshot");

    let names = |id: u64| -> WindowMetadata {
        session
            .window_metadata(WindowId::new(id), None)
            .expect("metadata")
            .expect("listed")
    };
    assert_eq!(names(2).app_names, ["Safari"]);
    assert_eq!(names(1).app_names, ["Calculadora"]);
}
