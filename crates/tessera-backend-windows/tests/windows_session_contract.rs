// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows User32, UIPI, DWM, and Desktop GUID contract tests.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{
    BindingOwner, GeometryRequest, GeometryStatus, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, KeyChord, Modifiers, RequestStatus,
    ShortcutAction, UnresolvedReason, WindowFocusRequest, WindowMaximize, WindowMinimize,
    WindowState, WindowStateOutcome,
};
use tessera_backend::operation::{DiagnosticCode, OperationResult};
use tessera_backend::registry::{BackendError, SessionDriver};
use tessera_backend::{BackendEvent, EVENT_QUEUE_LIMIT, SessionInvalidation};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_test_support::FakeClock;
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::observed::Observed::{Known, Unknown};
use tessera_core::observed::{Unobserved, WindowMembership};

use tessera_backend_windows::client::Win32Client;
use tessera_backend_windows::fake::FakeWin32Client;
use tessera_backend_windows::session::WindowsUser32Session;
use tessera_backend_windows::types::{
    BORDERLESS_STYLE, DesktopGuid, Hwnd, MonitorInfoRecord, OVERLAPPED_STYLE, RawRect,
    Win32WindowRecord, WinEvent,
};

fn setup_test_session() -> (
    Arc<FakeWin32Client>,
    FakeClock,
    WindowsUser32Session<FakeWin32Client>,
) {
    let client = Arc::new(FakeWin32Client::new());
    let clock = FakeClock::default();
    let session = WindowsUser32Session::new(client.clone(), Arc::new(clock.clone()));

    // Insert primary monitor
    client.insert_monitor(MonitorInfoRecord {
        edid: None,
        monitor_id: 1,
        name: "DISPLAY1".into(),
        friendly_name: None,
        monitor_rect: RawRect::new(0, 0, 1920, 1080),
        work_area: RawRect::new(0, 0, 1920, 1040),
        is_primary: true,
        dpi_x: 96,
        dpi_y: 96,
        size_mm: None,
    });

    (client, clock, session)
}

#[test]
fn a_refused_elevated_operation_is_not_bypassed() {
    let (client, _clock, session) = setup_test_session();

    // HWND 100: elevated target process (UIPI barrier)
    let hwnd = Hwnd::new(100);
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Administrator: Command Prompt".into(),
        class_name: "ConsoleWindowClass".into(),
        process_id: 1001,
        window_rect: RawRect::new(100, 100, 600, 500),
        extended_frame_bounds: RawRect::new(108, 108, 592, 492),
        ..window(0, None)
    });
    client.elevated.lock().unwrap().insert(hwnd);

    let window_id = hwnd.to_window_id();
    let target_rect = Rect::new(200, 200, 400, 300).unwrap();

    // Attempting to move or resize an elevated window yields Denied (PermissionRequired)
    let res = session
        .request(window_id, target_rect)
        .expect("operation result");
    match res {
        OperationResult::Denied { reason } => {
            assert_eq!(reason, tessera_backend::DiagnosticCode::PermissionRequired);
        }
        other => panic!("expected Denied(PermissionRequired), got {other:?}"),
    }

    // Zero bypass: set_window_pos was attempted, returned ERROR_ACCESS_DENIED,
    // and no retry/elevation/shim was invoked.
    assert_eq!(client.set_window_pos_calls.load(Ordering::SeqCst), 1);

    // Attempting to focus an elevated window also yields Denied (PermissionRequired)
    let focus_res = session.focus(window_id).expect("operation result");
    match focus_res {
        OperationResult::Denied { reason } => {
            assert_eq!(reason, tessera_backend::DiagnosticCode::PermissionRequired);
        }
        other => panic!("expected Denied(PermissionRequired), got {other:?}"),
    }
}

#[test]
fn an_elevated_window_is_never_listed_so_never_tiled() {
    let (client, _clock, session) = setup_test_session();
    let elevated = Hwnd::new(100);
    client.insert_window(Win32WindowRecord {
        hwnd: elevated,
        ..window(0, None)
    });
    client.elevated.lock().unwrap().insert(elevated);
    client.insert_window(Win32WindowRecord {
        hwnd: Hwnd::new(101),
        ..window(0, None)
    });

    let listed: Vec<_> = session
        .snapshot()
        .expect("snapshot")
        .windows
        .iter()
        .map(|info| info.window)
        .collect();
    assert_eq!(listed, [Hwnd::new(101).to_window_id()]);
}

#[test]
fn a_workspace_move_is_not_offered_because_the_system_only_moves_own_windows() {
    let (_client, _clock, session) = setup_test_session();

    // `MoveWindowToDesktop` refuses the windows of other processes, and those are the only
    // ones Tessera manages: offering the move would report a refusal on every use.
    assert!(session.window_workspace_move().is_none());
    assert!(
        !session
            .session_operations()
            .contains(BackendOperation::WindowWorkspaceMove)
    );
    assert!(!OperationSet::served_by(&session).contains(BackendOperation::WindowWorkspaceMove));
}

#[test]
fn dwm_extended_frame_bounds_compensation_and_set_window_pos_reread_confirmation() {
    let (client, _clock, session) = setup_test_session();

    let hwnd = Hwnd::new(401);
    // Window with 8px drop shadow margins:
    // window_rect: 100..500 (width 400)
    // dwm_bounds: 108..492 (visible width 384)
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Compensated Window".into(),
        process_id: 4001,
        ..window(0, None)
    });

    let target_visible_rect = Rect::new(200, 200, 800, 600).unwrap();

    let res = session
        .request(hwnd.to_window_id(), target_visible_rect)
        .expect("geometry request");

    match res {
        OperationResult::Applied { observed, .. } => {
            assert_eq!(observed.requested, target_visible_rect);
            assert_eq!(observed.effective, target_visible_rect);
            assert_eq!(observed.status, GeometryStatus::Applied);
        }
        other => panic!("expected Applied, got {other:?}"),
    }

    // SetWindowPos received compensated bounds (200 - 8 = 192, width = 800 + 16 = 816)
    let win = client.windows.lock().unwrap().get(&hwnd).cloned().unwrap();
    assert_eq!(win.window_rect.left, 192);
    assert_eq!(win.window_rect.top, 192);
    assert_eq!(win.window_rect.right, 192 + 816);
    assert_eq!(win.window_rect.bottom, 192 + 616);

    // Visible DWM bounds matched the requested tiling rect exactly
    assert_eq!(win.extended_frame_bounds.left, 200);
    assert_eq!(win.extended_frame_bounds.top, 200);
    assert_eq!(win.extended_frame_bounds.right, 1000);
    assert_eq!(win.extended_frame_bounds.bottom, 800);
}

fn chord(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.into(),
            modifiers: Modifiers {
                control: true,
                alt: true,
                ..Modifiers::NONE
            },
        },
        action,
    }
}

#[test]
fn a_taken_hotkey_is_a_registration_only_collision_not_an_error() {
    let (client, _clock, session) = setup_test_session();
    // Another application holds ctrl+alt+J (virtual key 0x4A).
    client.hotkeys.lock().unwrap().insert(900, (0x0003, 0x4A));

    let taken = chord("j", ShortcutAction::FocusMain);
    let free = chord("k", ShortcutAction::SwapMain);
    let res = GlobalHotkeyRegister::register(&session, &[taken.clone(), free]).expect("register");
    let OperationResult::Applied { observed, .. } = res else {
        panic!("expected Applied, got {res:?}");
    };
    let HotkeyRegisterOutcome::Executed { collisions } = observed else {
        panic!("expected Executed");
    };
    assert_eq!(collisions.len(), 1);
    assert_eq!(collisions[0].binding, taken);
    assert_eq!(collisions[0].owner, BindingOwner::Occupied { owner: None });
    // The free chord went in under the uppercase virtual key, not the lowercase ASCII code.
    assert!(
        client
            .hotkeys
            .lock()
            .unwrap()
            .values()
            .any(|&(m, vk)| m == 0x0003 && vk == 0x4B)
    );
}

#[test]
fn registering_again_replaces_the_held_chords_and_actions() {
    let (client, _clock, session) = setup_test_session();
    GlobalHotkeyRegister::register(
        &session,
        &[
            chord("j", ShortcutAction::FocusMain),
            chord("k", ShortcutAction::FocusMain),
        ],
    )
    .expect("register A");
    let old_ids: Vec<_> = client.hotkeys.lock().unwrap().keys().copied().collect();

    let result = GlobalHotkeyRegister::register(
        &session,
        &[
            chord("j", ShortcutAction::SwapMain),
            chord("l", ShortcutAction::SwapMain),
        ],
    )
    .expect("register B");
    let OperationResult::Applied { observed, .. } = result else {
        panic!("expected Applied, got {result:?}");
    };
    assert!(observed.collisions().is_empty());
    let held = client.hotkeys.lock().unwrap().clone();
    assert_eq!(held.len(), 2);
    assert!(held.values().any(|&chord| chord == (3, 0x4A)));
    assert!(held.values().any(|&chord| chord == (3, 0x4C)));
    for id in old_ids {
        client.push_event(WinEvent::Hotkey(id));
    }
    for id in held.keys() {
        client.push_event(WinEvent::Hotkey(*id));
    }
    let events = session.events().unwrap();
    assert!(events.iter().all(|event| {
        !matches!(
            event,
            BackendEvent::ShortcutTriggered(ShortcutAction::FocusMain)
        )
    }));
    assert!(
        events
            .iter()
            .filter(|event| matches!(
                event,
                BackendEvent::ShortcutTriggered(ShortcutAction::SwapMain)
            ))
            .count()
            >= 2
    );
}

#[test]
fn registering_again_reports_failed_release_and_preserves_owned_grabs() {
    let (client, _clock, session) = setup_test_session();
    GlobalHotkeyRegister::register(&session, &[chord("j", ShortcutAction::FocusMain)])
        .expect("register A");
    let old_id = *client
        .hotkeys
        .lock()
        .unwrap()
        .keys()
        .next()
        .expect("old id");
    client.unregister_fails.store(true, Ordering::Release);
    let result = GlobalHotkeyRegister::register(&session, &[chord("k", ShortcutAction::SwapMain)])
        .expect("partial result");
    assert!(matches!(
        result,
        OperationResult::Partial {
            detail: DiagnosticCode::IncompleteObservation,
            ..
        }
    ));
    assert_eq!(client.hotkeys.lock().unwrap().len(), 1);
    assert_eq!(
        client
            .hotkeys
            .lock()
            .unwrap()
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [old_id]
    );
    client.push_event(WinEvent::Hotkey(old_id));
    client.push_event(WinEvent::Hotkey(old_id + 1));
    assert_eq!(
        session.events().expect("events"),
        [BackendEvent::ShortcutTriggered(ShortcutAction::FocusMain)]
    );
    client.unregister_fails.store(false, Ordering::Release);
    GlobalHotkeyUnregister::unregister(&session).expect("retry release");
    assert!(client.hotkeys.lock().unwrap().is_empty());
}
#[test]
fn windows_suppresses_repeats_for_every_registered_action() {
    let (client, _clock, session) = setup_test_session();
    GlobalHotkeyRegister::register(
        &session,
        &[
            chord("j", ShortcutAction::FocusMain),
            chord("k", ShortcutAction::ShowShortcuts),
        ],
    )
    .expect("register");

    let repeat_flags = client.repeat_suppressed.lock().unwrap();
    assert_eq!(repeat_flags.len(), 2);
    assert!(repeat_flags.values().all(|suppress| *suppress));
}

#[test]
fn a_key_without_a_virtual_key_is_unresolved_and_never_registered() {
    let (client, _clock, session) = setup_test_session();
    let bad = chord("nonsense-key", ShortcutAction::FocusMain);
    let res = GlobalHotkeyRegister::register(&session, &[bad]).expect("register");
    let OperationResult::Applied { observed, .. } = res else {
        panic!("expected Applied, got {res:?}");
    };
    assert!(matches!(
        observed.collisions()[0].owner,
        BindingOwner::Unresolved { .. }
    ));
    assert!(client.hotkeys.lock().unwrap().is_empty());
}

/// Every spelling the preferences accept, from `tessera-core`: a key added there fails this
/// test until Windows maps it.
fn config_named_keys() -> Vec<String> {
    tessera_core::actions::keys::named_key_spellings()
        .map(str::to_owned)
        .collect()
}

/// Win32 has no virtual key past F24, so the config's F25-F35 are one allowed gap. The other is
/// the shifted ASCII punctuation (`!`, `{`, `_`...) the config also carries as single characters:
/// it has no virtual key of its own, only a layout lookup plus Shift.
#[test]
fn every_unshifted_key_the_config_accepts_has_a_virtual_key() {
    let mut keys = config_named_keys();
    keys.extend(('a'..='z').chain('0'..='9').map(String::from));
    keys.extend((1..=24).map(|n| format!("f{n}")));
    // Every unshifted punctuation key of the US layout, spelled as the character itself.
    keys.extend("`-=[]\\;',./".chars().map(String::from));

    let mut unmapped = Vec::new();
    for key in &keys {
        assert!(
            tessera_core::actions::keys::accelerator_key(key).is_some(),
            "{key} is not a canonical key"
        );
        let (_client, _clock, session) = setup_test_session();
        let res =
            GlobalHotkeyRegister::register(&session, &[chord(key, ShortcutAction::FocusMain)])
                .expect("register");
        let OperationResult::Applied { observed, .. } = res else {
            panic!("expected Applied, got {res:?}");
        };
        if matches!(
            observed.collisions().first().map(|c| &c.owner),
            Some(BindingOwner::Unresolved { .. })
        ) {
            unmapped.push(key.as_str());
        }
    }
    assert!(unmapped.is_empty(), "no virtual key for {unmapped:?}");
}

#[test]
fn punctuation_names_resolve_like_macos() {
    for key in [
        "semicolon",
        "slash",
        "grave",
        "backslash",
        "apostrophe",
        "quote",
    ] {
        let (_client, _clock, session) = setup_test_session();
        let res =
            GlobalHotkeyRegister::register(&session, &[chord(key, ShortcutAction::FocusMain)])
                .expect("register");
        let OperationResult::Applied { observed, .. } = res else {
            panic!("expected Applied, got {res:?}");
        };
        assert!(
            !matches!(
                observed.collisions().first().map(|c| &c.owner),
                Some(BindingOwner::Unresolved { .. })
            ),
            "{key} unresolved"
        );
    }
}

#[test]
fn unregister_releases_only_what_tessera_registered() {
    let (client, _clock, session) = setup_test_session();
    client.hotkeys.lock().unwrap().insert(900, (0x0001, 0x41));
    GlobalHotkeyRegister::register(&session, &[chord("j", ShortcutAction::FocusMain)])
        .expect("register");
    GlobalHotkeyUnregister::unregister(&session).expect("unregister");
    let left = client.hotkeys.lock().unwrap().clone();
    assert_eq!(left.len(), 1);
    assert!(left.contains_key(&900));
}

#[test]
fn unregister_failure_restores_the_session_hotkey_list() {
    let (client, _clock, session) = setup_test_session();
    GlobalHotkeyRegister::register(&session, &[chord("j", ShortcutAction::FocusMain)])
        .expect("register");
    // Force unregister to fail, as it does when the pump times out or cancels.
    client.unregister_fails.store(true, Ordering::Release);
    let error = GlobalHotkeyUnregister::unregister(&session);
    assert!(error.is_err());
    // The hotkey was not released system-wide: the session must still know it,
    // so a subsequent unregister retries it rather than losing track of it.
    client.unregister_fails.store(false, Ordering::Release);
    let result = GlobalHotkeyUnregister::unregister(&session).expect("retry unregister");
    assert_eq!(result.observed(), Some(&HotkeyUnregisterOutcome::Executed));
    assert!(client.hotkeys.lock().unwrap().is_empty());
}

#[test]
fn client_events_become_backend_events_and_the_hotkey_names_its_action() {
    let (client, _clock, session) = setup_test_session();
    GlobalHotkeyRegister::register(&session, &[chord("j", ShortcutAction::FocusMain)])
        .expect("register");
    let id = *client.hotkeys.lock().unwrap().keys().next().expect("id");
    let hwnd = Hwnd::new(55);
    for event in [
        WinEvent::Created(hwnd),
        WinEvent::Foreground(Some(hwnd)),
        WinEvent::Hotkey(id),
        WinEvent::Hotkey(id + 1000),
        WinEvent::Destroyed(hwnd),
    ] {
        client.push_event(event);
    }
    let events = session.events().expect("events");
    assert_eq!(
        events,
        vec![
            BackendEvent::WindowAppeared(hwnd.to_window_id()),
            BackendEvent::ActiveWindowChanged(Some(hwnd.to_window_id())),
            BackendEvent::ShortcutTriggered(ShortcutAction::FocusMain),
            BackendEvent::WindowDisappeared(hwnd.to_window_id()),
        ]
    );
    assert!(session.events().expect("drained").is_empty());
}

#[test]
fn a_geometry_the_system_did_not_apply_is_not_reported_as_applied() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(500);
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Stubborn".into(),
        process_id: 5000,
        window_rect: RawRect::new(0, 0, 400, 300),
        extended_frame_bounds: RawRect::new(0, 0, 400, 300),
        ..window(0, None)
    });
    client.clamp_set_window_pos_to(RawRect::new(0, 0, 640, 480));
    let res = session
        .request(hwnd.to_window_id(), Rect::new(10, 10, 1000, 700).unwrap())
        .expect("geometry request");
    assert!(
        matches!(res, OperationResult::Partial { .. }),
        "got {res:?}"
    );
    // A window that refuses a size keeps its margins: it is not placed a second time.
    assert_eq!(client.set_window_pos_calls.load(Ordering::SeqCst), 1);
}

/// A placement the system accepted but no read confirms is unconfirmed: a delivered
/// request is not an applied change.
#[test]
fn an_accepted_placement_no_read_confirms_is_unconfirmed_not_applied() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(502);
    client.insert_window(Win32WindowRecord {
        hwnd,
        window_rect: RawRect::new(0, 0, 400, 300),
        extended_frame_bounds: RawRect::new(0, 0, 400, 300),
        ..window(0, None)
    });
    // The frame reads back empty: nothing confirms where the window went.
    client.clamp_set_window_pos_to(RawRect::new(10, 10, 10, 10));
    let res = session
        .request(hwnd.to_window_id(), Rect::new(10, 10, 800, 600).unwrap())
        .expect("geometry request");
    assert_eq!(client.set_window_pos_calls.load(Ordering::SeqCst), 1);
    assert!(
        matches!(
            res,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation,
            }
        ),
        "got {res:?}"
    );
}

/// One window closing between two placements costs the other one nothing: each outcome is
/// its own window's.
#[test]
fn a_vanished_window_does_not_consume_another_windows_outcome() {
    let (client, _clock, session) = setup_test_session();
    let kept = Hwnd::new(503);
    let gone = Hwnd::new(504);
    for hwnd in [kept, gone] {
        client.insert_window(Win32WindowRecord {
            hwnd,
            window_rect: RawRect::new(0, 0, 400, 300),
            extended_frame_bounds: RawRect::new(0, 0, 400, 300),
            ..window(0, None)
        });
    }
    client.windows.lock().unwrap().remove(&gone);
    let target = Rect::new(10, 10, 800, 600).unwrap();
    let lost = session.request(gone.to_window_id(), target);
    assert!(
        !matches!(lost, Ok(OperationResult::Applied { .. })),
        "got {lost:?}"
    );
    let placed = session
        .request(kept.to_window_id(), target)
        .expect("geometry request");
    let OperationResult::Applied { observed, .. } = placed else {
        panic!("expected Applied, got {placed:?}");
    };
    assert_eq!(observed.window, kept.to_window_id());
    assert_eq!(observed.effective, target);
}

#[test]
fn a_geometry_the_app_ignored_is_rejected_not_clamped() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(501);
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Ignores SetWindowPos".into(),
        process_id: 5001,
        window_rect: RawRect::new(0, 0, 400, 300),
        extended_frame_bounds: RawRect::new(0, 0, 400, 300),
        ..window(0, None)
    });
    client.clamp_set_window_pos_to(RawRect::new(0, 0, 400, 300));
    let res = session
        .request(hwnd.to_window_id(), Rect::new(10, 10, 1000, 700).unwrap())
        .expect("geometry request");
    let OperationResult::Partial {
        observed: Some(o), ..
    } = res
    else {
        panic!("expected Partial, got {res:?}");
    };
    assert_eq!(o.status, GeometryStatus::Rejected);
}

#[test]
fn a_text_key_without_control_alt_or_super_is_refused_and_never_registered() {
    let (client, _clock, session) = setup_test_session();
    for modifiers in [
        Modifiers::NONE,
        Modifiers {
            shift: true,
            ..Modifiers::NONE
        },
    ] {
        let mut binding = chord("j", ShortcutAction::FocusMain);
        binding.chord.modifiers = modifiers;
        let res = GlobalHotkeyRegister::register(&session, &[binding]).expect("register");
        let OperationResult::Applied {
            observed: HotkeyRegisterOutcome::Executed { collisions },
            ..
        } = res
        else {
            panic!("expected Applied/Executed, got {res:?}");
        };
        assert_eq!(
            collisions[0].owner,
            BindingOwner::Unresolved {
                reason: UnresolvedReason::UnmodifiedTextKey
            }
        );
        assert!(client.hotkeys.lock().unwrap().is_empty());
    }
    // A key that types nothing needs no modifier.
    let mut f5 = chord("f5", ShortcutAction::FocusMain);
    f5.chord.modifiers = Modifiers::NONE;
    let res = GlobalHotkeyRegister::register(&session, &[f5]).expect("register");
    let OperationResult::Applied {
        observed: HotkeyRegisterOutcome::Executed { collisions },
        ..
    } = res
    else {
        panic!("expected Applied/Executed");
    };
    assert!(collisions.is_empty());
}

#[test]
fn focus_restores_the_previous_placement_even_if_foreground_already_matches() {
    use tessera_backend::facets::FocusOutcome;

    for maximized in [false, true] {
        let (client, _, session) = setup_test_session();
        let hwnd = Hwnd::new(600);
        let id = hwnd.to_window_id();
        client.insert_window(Win32WindowRecord {
            is_maximized: maximized,
            ..window(600, None)
        });
        client.show_window_minimize(hwnd).unwrap();
        client.set_foreground(Some(hwnd));
        assert!(client.windows.lock().unwrap()[&hwnd].is_minimized);

        assert!(matches!(
            session.focus(id).unwrap(),
            OperationResult::Applied { observed: FocusOutcome::Executed { window }, .. } if window == id
        ));
        let windows = client.windows.lock().unwrap();
        assert!(!windows[&hwnd].is_minimized);
        assert_eq!(windows[&hwnd].is_maximized, maximized);
    }
}

#[test]
fn focus_refuses_an_ignored_restore_before_requesting_foreground() {
    let (client, _, session) = setup_test_session();
    client.insert_window(Win32WindowRecord {
        is_minimized: true,
        ..window(600, None)
    });
    client.ignore_show_window.store(true, Ordering::SeqCst);
    assert_eq!(
        session.focus(Hwnd::new(600).to_window_id()).unwrap(),
        OperationResult::Denied {
            reason: DiagnosticCode::RequestFailed,
        }
    );
    assert_eq!(client.set_foreground_calls.load(Ordering::SeqCst), 0);
}

#[test]
fn a_show_state_change_counts_only_after_the_reread_confirms_it() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(600);
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Ignores ShowWindow".into(),
        process_id: 6000,
        window_rect: RawRect::new(0, 0, 400, 300),
        extended_frame_bounds: RawRect::new(0, 0, 400, 300),
        ..window(0, None)
    });
    let applied = session
        .minimize_window(hwnd.to_window_id())
        .expect("minimize");
    assert!(
        matches!(applied, OperationResult::Applied { .. }),
        "got {applied:?}"
    );

    client.set_foreground(None);
    client.ignore_show_window.store(true, Ordering::SeqCst);
    let ignored = session
        .maximize_window(hwnd.to_window_id())
        .expect("maximize");
    assert!(
        matches!(ignored, OperationResult::Partial { .. }),
        "got {ignored:?}"
    );
}

fn window(hwnd: u64, desktop: Option<DesktopGuid>) -> Win32WindowRecord {
    Win32WindowRecord {
        hwnd: Hwnd::new(hwnd),
        title: "App".into(),
        class_name: "AppClass".into(),
        process_id: 7000,
        is_visible: true,
        is_minimized: false,
        is_maximized: false,
        // 8px of invisible margin on every side.
        window_rect: RawRect::new(100, 100, 500, 400),
        extended_frame_bounds: RawRect::new(108, 108, 492, 392),
        desktop_id: Known(desktop),
        monitor_id: 1,
    }
}

#[test]
fn the_snapshot_workspace_is_the_desktop_the_user_is_on() {
    let (client, _clock, session) = setup_test_session();
    let (first, second) = (DesktopGuid::new([1; 16]), DesktopGuid::new([2; 16]));

    client.insert_window(window(1, Some(first)));
    client.set_foreground(Some(Hwnd::new(1)));
    let on_first = session.snapshot().expect("snapshot");
    assert_eq!(on_first.workspace, session.get_or_register_desktop(first));

    // Switching desktops cloaks the first one's windows, so only the new desktop's are listed,
    // next to a pinned window (no desktop of its own) that has the foreground.
    client.windows.lock().unwrap().clear();
    client.insert_window(window(2, Some(second)));
    client.insert_window(window(3, None));
    client.set_foreground(Some(Hwnd::new(3)));
    let on_second = session.snapshot().expect("snapshot");
    assert_eq!(on_second.workspace, session.get_or_register_desktop(second));
    assert_ne!(on_second.workspace, on_first.workspace);
    assert!(
        on_second
            .windows
            .iter()
            .all(|w| w.membership.contains(on_second.workspace)),
        "a pinned window is on the desktop the user is on"
    );

    // An empty desktop names none: the last one known stays.
    client.windows.lock().unwrap().clear();
    let empty = session.snapshot().expect("snapshot");
    assert_eq!(empty.workspace, on_second.workspace);
}

#[test]
fn a_pinned_window_is_reported_sticky_and_not_tied_to_the_active_desktop() {
    let (client, _clock, session) = setup_test_session();
    let (first, second) = (DesktopGuid::new([1; 16]), DesktopGuid::new([2; 16]));

    let regular_first = Hwnd::new(1);
    let pinned = Hwnd::new(2);
    client.insert_window(window(regular_first.raw(), Some(first)));
    client.insert_window(window(pinned.raw(), None));
    client.set_foreground(Some(regular_first));

    let on_first = session.snapshot().expect("first snapshot");
    let first_ws = session.get_or_register_desktop(first);
    assert_eq!(on_first.workspace, first_ws);

    let regular_info = on_first
        .windows
        .iter()
        .find(|w| w.window == regular_first.to_window_id())
        .expect("regular window on first desktop");
    assert_eq!(regular_info.state.sticky, Known(false));
    assert_eq!(regular_info.membership, WindowMembership::One(first_ws));

    let pinned_first = on_first
        .windows
        .iter()
        .find(|w| w.window == pinned.to_window_id())
        .expect("pinned window on first desktop");
    assert_eq!(pinned_first.state.sticky, Known(true));
    assert_eq!(pinned_first.membership, WindowMembership::All);

    // Switch to the second desktop: the first desktop's regular window is cloaked,
    // while the pinned window remains visible with no desktop GUID.
    let regular_second = Hwnd::new(3);
    client.windows.lock().unwrap().clear();
    client.insert_window(window(regular_second.raw(), Some(second)));
    client.insert_window(window(pinned.raw(), None));
    client.set_foreground(Some(regular_second));

    let on_second = session.snapshot().expect("second snapshot");
    let second_ws = session.get_or_register_desktop(second);
    assert_eq!(on_second.workspace, second_ws);
    assert_ne!(on_second.workspace, on_first.workspace);

    let pinned_second = on_second
        .windows
        .iter()
        .find(|w| w.window == pinned.to_window_id())
        .expect("pinned window on second desktop");
    assert_eq!(pinned_second.state.sticky, Known(true));
    assert_eq!(pinned_second.membership, WindowMembership::All);
}

/// A failed desktop read is not a pinned window: membership and sticky stay unread.
#[test]
fn a_failed_desktop_read_leaves_membership_and_sticky_unknown() {
    let (client, _clock, session) = setup_test_session();
    let unread = Hwnd::new(1);
    client.insert_window(Win32WindowRecord {
        desktop_id: Unknown(Unobserved::Unread),
        ..window(unread.raw(), None)
    });

    let snapshot = session.snapshot().expect("snapshot");
    let info = snapshot
        .windows
        .iter()
        .find(|w| w.window == unread.to_window_id())
        .expect("listed");
    assert_eq!(
        info.membership,
        WindowMembership::Unknown(Unobserved::Unread)
    );
    assert_eq!(info.state.sticky, Unknown(Unobserved::Unread));
}

/// The desktops are discovered through a map; the snapshot lists them by ascending id, and the
/// debug environment reports the same count and the desktop the user is on, not fixed values.
#[test]
fn the_discovered_desktops_are_listed_in_id_order_and_reported_by_the_environment() {
    let (client, _clock, session) = setup_test_session();
    let guids: Vec<DesktopGuid> = (1..=8).map(|n| DesktopGuid::new([n; 16])).collect();
    let ids: Vec<WorkspaceId> = guids
        .iter()
        .map(|guid| session.get_or_register_desktop(*guid))
        .collect();
    // The other desktops' windows are cloaked: not listed, but they keep the desktops alive.
    *client.cloaked_desktops.lock().unwrap() = guids.clone();
    client.insert_window(window(1, Some(guids[2])));
    client.set_foreground(Some(Hwnd::new(1)));

    let snapshot = session.snapshot().expect("snapshot");
    assert_eq!(snapshot.workspaces, ids);
    assert_eq!(snapshot.workspace, ids[2]);
    assert_eq!(snapshot.workspace_names.len(), ids.len());

    let environment = session
        .inspection()
        .expect("inspection facet")
        .environment()
        .expect("environment");
    assert_eq!(environment.current_desktop, Some(2));
    assert_eq!(environment.desktop_count, ids.len() as u32);
    assert_eq!(environment.desktop_names, snapshot.workspace_names);
}

#[test]
fn reversing_desktop_enumeration_keeps_the_same_ids_and_labels() {
    let [first, second, third] = [1, 2, 3].map(|n| DesktopGuid::new([n; 16]));
    let read = |elsewhere| {
        let (client, _clock, session) = setup_test_session();
        client.insert_window(window(1, Some(second)));
        client.set_foreground(Some(Hwnd::new(1)));
        *client.cloaked_desktops.lock().unwrap() = elsewhere;

        let snapshot = session.snapshot().expect("inventory with cloaked desktops");
        let environment = session.inspection().unwrap().environment().unwrap();
        assert_eq!(environment.desktop_names, snapshot.workspace_names);
        // The foreground is registered first. The remaining IDs are allocated in GUID order.
        assert_eq!(
            snapshot.workspace_keys,
            [second, first, third].map(|guid| guid.to_string())
        );
        assert_eq!(snapshot.workspace, snapshot.workspaces[0]);
        (
            snapshot.workspaces,
            snapshot.workspace_keys,
            snapshot.workspace_names,
        )
    };
    assert_eq!(read(vec![first, third]), read(vec![third, first]));
}

#[test]
fn a_closed_desktop_leaves_the_snapshot_and_the_others_keep_their_ids() {
    let (client, _clock, session) = setup_test_session();
    let guids: Vec<DesktopGuid> = (1..=3).map(|n| DesktopGuid::new([n; 16])).collect();
    let ids: Vec<WorkspaceId> = guids
        .iter()
        .map(|guid| session.get_or_register_desktop(*guid))
        .collect();
    client.insert_window(window(1, Some(guids[0])));
    client.set_foreground(Some(Hwnd::new(1)));
    *client.cloaked_desktops.lock().unwrap() = vec![guids[1], guids[2]];
    assert_eq!(session.snapshot().expect("snapshot").workspaces, ids);

    // The user closes the second desktop: no window names it any more.
    *client.cloaked_desktops.lock().unwrap() = vec![guids[2]];
    let snapshot = session.snapshot().expect("snapshot");
    assert_eq!(snapshot.workspaces, vec![ids[0], ids[2]]);
    assert_eq!(session.get_or_register_desktop(guids[2]), ids[2]);
    let environment = session
        .inspection()
        .expect("inspection facet")
        .environment()
        .expect("environment");
    assert_eq!(environment.desktop_count, 2);
    assert_eq!(environment.current_desktop, Some(0));

    // A new desktop never gets an id handed out before; the one that comes back has its own.
    let opened = session.get_or_register_desktop(DesktopGuid::new([4; 16]));
    assert!(ids.iter().all(|id| *id != opened));
    assert_eq!(session.get_or_register_desktop(guids[1]), ids[1]);
}

#[test]
fn the_text_of_a_desktop_has_the_order_of_its_bytes_and_reads_back() {
    let desktop = DesktopGuid::new(std::array::from_fn(|at| at as u8));
    let text = "00010203-0405-0607-0809-0a0b0c0d0e0f";
    assert_eq!(desktop.to_string(), text);
    assert_eq!(DesktopGuid::from_text(text), Some(desktop));
    for wrong in ["", "00010203", "zz010203-0405-0607-0809-0a0b0c0d0e0f"] {
        assert_eq!(DesktopGuid::from_text(wrong), None, "{wrong}");
    }
}

/// The next session starts while another desktop is in front: each desktop has its number again.
#[test]
fn a_desktop_has_the_same_id_after_a_restart_whatever_desktop_is_in_front() {
    let guids = [DesktopGuid::new([1; 16]), DesktopGuid::new([2; 16])];
    let read = |front: usize, known: &BTreeMap<String, WorkspaceId>, next| {
        let (client, _clock, session) = setup_test_session();
        assert!(session.restore_workspace_ids(known, next));
        client.insert_window(window(1, Some(guids[front])));
        client.set_foreground(Some(Hwnd::new(1)));
        *client.cloaked_desktops.lock().unwrap() = vec![guids[1 - front]];
        let snapshot = session.snapshot().expect("snapshot");
        let keys = snapshot.workspace_keys.into_iter();
        let ids: BTreeMap<_, _> = keys.zip(snapshot.workspaces).collect();
        (ids, snapshot.workspace)
    };
    let (first, on_first) = read(0, &BTreeMap::new(), WorkspaceId::FIRST);
    let (second, on_second) = read(1, &first, WorkspaceId::new(3));
    assert_eq!(first, second);
    assert_eq!(first[&guids[0].to_string()], on_first);
    assert_eq!(first[&guids[1].to_string()], on_second);
}

/// The file is read only after the desktops were counted: its numbers take their place.
#[test]
fn numbers_restored_after_the_first_inventory_replace_the_counted_ones() {
    let guids = [DesktopGuid::new([1; 16]), DesktopGuid::new([2; 16])];
    let (client, _clock, session) = setup_test_session();
    client.insert_window(window(1, Some(guids[0])));
    client.set_foreground(Some(Hwnd::new(1)));
    *client.cloaked_desktops.lock().unwrap() = vec![guids[1]];
    let read = || {
        let snapshot = session.snapshot().expect("snapshot");
        let keys = snapshot.workspace_keys.into_iter();
        let ids: Vec<_> = keys.zip(snapshot.workspaces).collect();
        (ids, snapshot.workspace)
    };
    let [a, b] = guids.map(|guid| guid.to_string());
    let [one, two] = [1, 2].map(WorkspaceId::new);
    assert_eq!(read(), (vec![(a.clone(), one), (b.clone(), two)], one));
    let stored = [(a.clone(), two), (b.clone(), one)].into();
    assert!(session.restore_workspace_ids(&stored, WorkspaceId::new(3)));
    assert_eq!(read(), (vec![(b, one), (a, two)], two));
}

#[test]
fn cloaking_and_minimizing_windows_are_events_the_app_relayouts_on() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(70);
    let id = hwnd.to_window_id();
    client.insert_window(window(70, None));

    client.push_event(WinEvent::Cloaked(hwnd));
    client.push_event(WinEvent::Uncloaked(hwnd));
    client
        .windows
        .lock()
        .unwrap()
        .get_mut(&hwnd)
        .unwrap()
        .is_minimized = true;
    client.push_event(WinEvent::StateChanged(hwnd));
    assert_eq!(
        session.events().expect("events"),
        vec![
            BackendEvent::WindowDisappeared(id),
            BackendEvent::WindowAppeared(id),
            BackendEvent::WindowStateChanged {
                window: id,
                state: WindowState {
                    iconic: Known(true),
                    fullscreen: Known(false),
                    maximized: Known(false),
                    modal: Unknown(Unobserved::Unsupported),
                    sticky: Known(true),
                    off_space: Unknown(Unobserved::Unsupported),
                    fixed_size: Unknown(Unobserved::Unsupported),
                },
            },
        ]
    );

    // A window that can no longer be reread has no state to report.
    client.windows.lock().unwrap().clear();
    client.push_event(WinEvent::StateChanged(hwnd));
    assert!(session.events().expect("events").is_empty());
}

#[test]
fn a_lost_event_is_settled_by_the_next_complete_snapshot() {
    let (client, _clock, session) = setup_test_session();

    client.push_event(WinEvent::Lost);
    let delivered = session.events().expect("events");
    assert!(
        matches!(
            delivered[..],
            [BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::EventLoss,
                ..
            }]
        ),
        "got {delivered:?}"
    );

    // An inventory that failed does not release the session...
    client.enumeration_fails.store(true, Ordering::SeqCst);
    assert!(session.snapshot().is_err());
    assert!(session.events().expect("events").is_empty());

    // ...a complete one does, and the app is told exactly once.
    client.enumeration_fails.store(false, Ordering::SeqCst);
    session.snapshot().expect("snapshot");
    let released = session.events().expect("events");
    assert!(
        matches!(
            released[..],
            [BackendEvent::SnapshotReady { sequence: 1, .. }]
        ),
        "got {released:?}"
    );
    session.snapshot().expect("snapshot");
    assert!(session.events().expect("events").is_empty());
}

#[test]
fn an_overflowing_backlog_is_settled_by_the_next_complete_snapshot() {
    let (client, _clock, session) = setup_test_session();
    for raw in 0..=EVENT_QUEUE_LIMIT as u64 {
        client.push_event(WinEvent::Created(Hwnd::new(1000 + raw)));
    }

    let delivered = session.events().expect("events");
    assert!(
        matches!(
            delivered[0],
            BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::EventLoss,
                ..
            }
        ),
        "the overflow leads the drain"
    );
    session.snapshot().expect("snapshot");
    let released = session.events().expect("events");
    assert!(
        matches!(released[..], [BackendEvent::SnapshotReady { .. }]),
        "got {released:?}"
    );
}

#[test]
fn a_window_that_stopped_answering_is_refused_before_a_call_that_would_block() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(80);
    let id = hwnd.to_window_id();
    let target = Rect::new(200, 200, 800, 600).unwrap();
    client.insert_window(window(80, None));
    client.hung.lock().unwrap().insert(hwnd);

    assert!(matches!(
        session.request(id, target).expect("request"),
        OperationResult::Denied {
            reason: DiagnosticCode::RequestFailed
        }
    ));
    assert!(matches!(
        session.minimize_window(id).expect("minimize"),
        OperationResult::Denied {
            reason: DiagnosticCode::RequestFailed
        }
    ));
    // Neither reached the window.
    assert_eq!(client.set_window_pos_calls.load(Ordering::SeqCst), 0);
    assert!(!client.windows.lock().unwrap()[&hwnd].is_minimized);

    // Once it answers again, the same request goes through.
    client.hung.lock().unwrap().clear();
    assert!(session.request(id, target).expect("request").is_applied());
}

#[test]
fn a_move_that_changed_the_invisible_margins_places_the_window_again() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(90);
    let target = Rect::new(200, 200, 800, 600).unwrap();
    client.insert_window(window(90, None));
    // The target is on a monitor of another DPI: the margins grow 4px a side during the move.
    *client.margin_shift.lock().unwrap() = Some(4);

    let res = session
        .request(hwnd.to_window_id(), target)
        .expect("request");

    let OperationResult::Applied { observed, .. } = res else {
        panic!("expected Applied, got {res:?}");
    };
    assert_eq!(observed.effective, target);
    assert_eq!(client.set_window_pos_calls.load(Ordering::SeqCst), 2);
}

#[test]
fn windows_inspection_respects_redact_titles_contract() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(333);
    let secret_title = "Confidential Window Title - 2026";

    client.insert_window(Win32WindowRecord {
        hwnd,
        title: secret_title.into(),
        class_name: "SecretClass".into(),
        process_id: 3333,
        window_rect: RawRect::new(50, 50, 500, 400),
        extended_frame_bounds: RawRect::new(50, 50, 500, 400),
        ..window(0, None)
    });

    let facet = session.inspection().expect("windows inspection facet");
    let rules = tessera_core::rules::WindowRuleSet::default();

    // When redact_titles is false, exact title is preserved.
    let unredacted = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &rules,
        )
        .expect("unredacted windows inspection");
    let target_unredacted = unredacted
        .into_iter()
        .find(|w| w.id == hwnd.raw())
        .expect("target window in unredacted inspection");
    assert_eq!(target_unredacted.title, secret_title);

    // When redact_titles is true, title is replaced with REDACTED_TITLE.
    let redacted = facet
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Redacted,
            },
            &rules,
        )
        .expect("redacted windows inspection");
    let target_redacted = redacted
        .into_iter()
        .find(|w| w.id == hwnd.raw())
        .expect("target window in redacted inspection");
    assert_eq!(target_redacted.title, tessera_backend::REDACTED_TITLE);
    assert_eq!(target_redacted.app_name, "SecretClass");
    assert_eq!(target_redacted.pid, Some(3333));
}

/// A rule by `class_name` floats the window through the inspection, as on macOS.
#[test]
fn a_rule_by_class_name_floats_the_window_in_the_inspection() {
    let (client, _clock, session) = setup_test_session();
    let hwnd = Hwnd::new(334);
    client.insert_window(Win32WindowRecord {
        hwnd,
        class_name: "FloatMe".into(),
        window_rect: RawRect::new(0, 0, 1200, 900),
        extended_frame_bounds: RawRect::new(0, 0, 1200, 900),
        ..window(0, None)
    });
    let facet = session.inspection().expect("windows inspection facet");
    let floats = |class: &str| {
        let rules = tessera_core::rules::WindowRuleSet {
            floating_rules: vec![tessera_core::rules::WindowRule::new(class)],
            floating_is_blacklist: true,
            ..tessera_core::rules::WindowRuleSet::default()
        };
        facet
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect("windows")
            .into_iter()
            .find(|w| w.id == hwnd.raw())
            .expect("target window")
            .placement
            == tessera_core::rules::WindowPlacementClass::Floating
    };
    assert!(floats("FloatMe"), "a rule by class floats the window");
    assert!(!floats("Other"), "another class leaves it tiled");
}

// ── DPI: PerMonitorV2 reports physical pixels, the adapter speaks logical units ─────────────

/// A session whose only monitor runs at 150% (144 DPI): 2880x1620 physical pixels.
fn setup_144_dpi_session() -> (Arc<FakeWin32Client>, WindowsUser32Session<FakeWin32Client>) {
    let client = Arc::new(FakeWin32Client::new());
    let session = WindowsUser32Session::new(client.clone(), Arc::new(FakeClock::default()));
    client.insert_monitor(MonitorInfoRecord {
        edid: None,
        monitor_id: 1,
        name: "DISPLAY1".into(),
        friendly_name: None,
        monitor_rect: RawRect::new(0, 0, 2880, 1620),
        work_area: RawRect::new(0, 0, 2880, 1560),
        is_primary: true,
        dpi_x: 144,
        dpi_y: 144,
        size_mm: None,
    });
    (client, session)
}

fn only_output(
    session: &WindowsUser32Session<FakeWin32Client>,
) -> tessera_backend::facets::OutputId {
    use tessera_backend::facets::OutputEnumeration;
    session.outputs().expect("outputs")[0].output
}

#[test]
fn the_scale_of_an_output_is_its_dpi_over_96_exactly() {
    use tessera_backend::facets::OutputGeometry;
    use tessera_core::geometry::RationalScale;

    let (client, session) = setup_144_dpi_session();
    let output = only_output(&session);
    assert_eq!(
        session.scale(output).expect("scale"),
        RationalScale::new(3, 2).unwrap()
    );

    client.monitors.lock().unwrap()[0].dpi_x = 120;
    client.monitors.lock().unwrap()[0].dpi_y = 120;
    // A DPI change reaches Tessera as a display-change event, which drops the monitor cache.
    client.push_event(WinEvent::DisplayChanged);
    session.events().expect("events");
    assert_eq!(
        session.scale(output).expect("scale"),
        RationalScale::new(5, 4).unwrap()
    );
}

#[test]
fn different_horizontal_and_vertical_dpi_is_a_typed_error_not_an_average() {
    use tessera_backend::facets::OutputGeometry;

    let (client, session) = setup_144_dpi_session();
    let output = only_output(&session);
    client.monitors.lock().unwrap()[0].dpi_y = 96;
    client.push_event(WinEvent::DisplayChanged);
    session.events().expect("events");
    assert!(matches!(
        session.scale(output),
        Err(BackendError::Malformed { .. })
    ));
    assert!(matches!(
        session.work_area(output),
        Err(BackendError::Malformed { .. })
    ));
}

#[test]
fn the_work_area_at_144_dpi_is_two_thirds_of_the_physical_one() {
    use tessera_backend::facets::{OutputEnumeration, OutputGeometry};

    let (_client, session) = setup_144_dpi_session();
    let output = only_output(&session);
    assert_eq!(
        session.work_area(output).expect("work area"),
        Rect::new(0, 0, 1920, 1040).unwrap()
    );
    assert_eq!(
        session.outputs().expect("outputs")[0].frame,
        Some(Rect::new(0, 0, 1920, 1080).unwrap())
    );
}

#[test]
fn frames_read_at_144_dpi_are_logical() {
    let (client, session) = setup_144_dpi_session();
    client.insert_window(Win32WindowRecord {
        title: "Scaled".into(),
        process_id: 7001,
        window_rect: RawRect::new(288, 288, 1512, 1212),
        extended_frame_bounds: RawRect::new(300, 300, 1500, 1200),
        ..window(701, None)
    });
    let snapshot = session.snapshot().expect("snapshot");
    let window = &snapshot.windows[0];
    assert_eq!(window.frame, Rect::new(200, 200, 800, 600).unwrap());
    assert_eq!(window.client, window.frame);
    assert_eq!(window.extents, None);
    assert_eq!(snapshot.screen, Rect::new(0, 0, 1920, 1080).unwrap());

    client.push_event(WinEvent::Moved(Hwnd::new(701)));
    let events = session.events().expect("events");
    assert!(events.contains(&BackendEvent::WindowFrameChanged {
        window: Hwnd::new(701).to_window_id(),
        frame: Rect::new(200, 200, 800, 600).unwrap(),
    }));
}

#[test]
fn a_geometry_request_at_144_dpi_is_converted_to_physical_pixels_once() {
    let (client, session) = setup_144_dpi_session();
    let hwnd = Hwnd::new(702);
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Scaled".into(),
        process_id: 7002,
        window_rect: RawRect::new(100, 100, 700, 600),
        extended_frame_bounds: RawRect::new(112, 112, 688, 588),
        ..window(0, None)
    });

    let target = Rect::new(200, 200, 800, 600).unwrap();
    let res = session
        .request(hwnd.to_window_id(), target)
        .expect("request");
    match res {
        OperationResult::Applied { observed, .. } => {
            assert_eq!(observed.requested, target);
            assert_eq!(observed.effective, target);
            assert_eq!(observed.status, GeometryStatus::Applied);
        }
        other => panic!("expected Applied, got {other:?}"),
    }

    // SetWindowPos got the physical visible frame (300,300 1200x900) widened by the 12 px
    // margins: scaled once, not twice (twice would put the visible frame at 450,450).
    let win = client.windows.lock().unwrap().get(&hwnd).cloned().unwrap();
    assert_eq!(win.window_rect, RawRect::new(288, 288, 1512, 1212));
    assert_eq!(
        win.extended_frame_bounds,
        RawRect::new(300, 300, 1500, 1200)
    );
    assert_eq!(client.set_window_pos_calls.load(Ordering::SeqCst), 1);
}

// ── P1: mixed DPI shares one logical desktop; each monitor's logical origin comes from its
// physical neighbour, so outputs neither overlap nor leave a gap ───────────────────────────

fn dpi_monitor(id: u64, name: &str, rect: RawRect, dpi: u32, primary: bool) -> MonitorInfoRecord {
    MonitorInfoRecord {
        edid: None,
        monitor_id: id,
        name: name.into(),
        friendly_name: None,
        monitor_rect: rect,
        work_area: rect,
        is_primary: primary,
        dpi_x: dpi,
        dpi_y: dpi,
        size_mm: None,
    }
}

fn session_with_monitors(
    monitors: Vec<MonitorInfoRecord>,
) -> (Arc<FakeWin32Client>, WindowsUser32Session<FakeWin32Client>) {
    let client = Arc::new(FakeWin32Client::new());
    let session = WindowsUser32Session::new(client.clone(), Arc::new(FakeClock::default()));
    for monitor in monitors {
        client.insert_monitor(monitor);
    }
    (client, session)
}

fn plain_window(client: &FakeWin32Client, hwnd: u64, monitor_id: u64, rect: RawRect) {
    client.insert_window(Win32WindowRecord {
        title: format!("W{hwnd}"),
        process_id: 9000 + hwnd as u32,
        window_rect: rect,
        extended_frame_bounds: rect,
        monitor_id,
        ..window(hwnd, None)
    });
}

/// Requests `target` for `hwnd`, asserts it was observed as `Applied`, and returns the physical
/// extended frame the fake window now has.
fn request_and_read_physical(
    client: &FakeWin32Client,
    session: &WindowsUser32Session<FakeWin32Client>,
    hwnd: u64,
    target: Rect,
) -> RawRect {
    let res = session
        .request(Hwnd::new(hwnd).to_window_id(), target)
        .expect("request");
    assert!(
        matches!(res, OperationResult::Applied { .. }),
        "expected Applied, got {res:?}"
    );
    client
        .windows
        .lock()
        .unwrap()
        .get(&Hwnd::new(hwnd))
        .cloned()
        .unwrap()
        .extended_frame_bounds
}

fn output_frame(session: &WindowsUser32Session<FakeWin32Client>, name: &str) -> Option<Rect> {
    use tessera_backend::facets::OutputEnumeration;
    session
        .outputs()
        .expect("outputs")
        .into_iter()
        .find(|o| o.name == name)
        .expect("output present")
        .frame
}

#[test]
fn primary_100_and_secondary_150_to_the_right_share_one_logical_desktop() {
    // Primary 1920x1080 at 100%; secondary 1920x1080 physical at 150% = 1280x720 logical.
    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "P", RawRect::new(0, 0, 1920, 1080), 96, true),
        dpi_monitor(2, "S", RawRect::new(1920, 0, 3840, 1080), 144, false),
    ]);
    assert_eq!(
        output_frame(&session, "P"),
        Some(Rect::new(0, 0, 1920, 1080).unwrap())
    );
    assert_eq!(
        output_frame(&session, "S"),
        Some(Rect::new(1920, 0, 1280, 720).unwrap())
    );

    plain_window(&client, 801, 2, RawRect::new(1920, 0, 2400, 600));
    plain_window(&client, 802, 1, RawRect::new(0, 0, 500, 400));

    // Logical (2000,100) on the secondary is physical (1920+120, 0+150).
    let on_secondary = request_and_read_physical(
        &client,
        &session,
        801,
        Rect::new(2000, 100, 400, 300).unwrap(),
    );
    assert_eq!(on_secondary, RawRect::new(2040, 150, 2640, 600));

    // A request on the primary stays on the primary at 100%.
    let on_primary = request_and_read_physical(
        &client,
        &session,
        802,
        Rect::new(100, 100, 400, 300).unwrap(),
    );
    assert_eq!(on_primary, RawRect::new(100, 100, 500, 400));
}

#[test]
fn a_window_moves_from_100_percent_to_150_percent_with_the_target_frame() {
    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "P", RawRect::new(0, 0, 1920, 1080), 96, true),
        dpi_monitor(2, "S", RawRect::new(1920, 0, 4800, 1620), 144, false),
    ]);
    plain_window(&client, 803, 1, RawRect::new(100, 100, 500, 400));
    assert_eq!(
        request_and_read_physical(
            &client,
            &session,
            803,
            Rect::new(2000, 100, 400, 300).unwrap()
        ),
        RawRect::new(2040, 150, 2640, 600),
    );
}

#[test]
fn primary_150_and_secondary_100_to_the_right_share_one_logical_desktop() {
    // Primary 2880x1620 physical at 150% = 1920x1080 logical; secondary 1920x1080 at 100%.
    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "P", RawRect::new(0, 0, 2880, 1620), 144, true),
        dpi_monitor(2, "S", RawRect::new(2880, 0, 4800, 1080), 96, false),
    ]);
    assert_eq!(
        output_frame(&session, "P"),
        Some(Rect::new(0, 0, 1920, 1080).unwrap())
    );
    assert_eq!(
        output_frame(&session, "S"),
        Some(Rect::new(1920, 0, 1920, 1080).unwrap())
    );

    plain_window(&client, 811, 2, RawRect::new(2880, 0, 3200, 300));
    plain_window(&client, 812, 1, RawRect::new(0, 0, 500, 400));

    // Logical (2000,100) on the secondary is physical (2880+80, 100).
    let on_secondary = request_and_read_physical(
        &client,
        &session,
        811,
        Rect::new(2000, 100, 400, 300).unwrap(),
    );
    assert_eq!(on_secondary, RawRect::new(2960, 100, 3360, 400));

    // A request on the primary stays on the primary at 150%: logical 100 is physical 150.
    let on_primary = request_and_read_physical(
        &client,
        &session,
        812,
        Rect::new(100, 100, 400, 300).unwrap(),
    );
    assert_eq!(on_primary, RawRect::new(150, 150, 750, 600));
}

#[test]
fn a_150_then_125_percent_chain_left_of_the_primary_keeps_negative_logical_origins() {
    // Primary 1920x1080 at 100% at (0,0). Left of it, a 125% monitor 2400x1200 physical
    // (1920x960 logical) whose top is 300 physical px above the primary's top. Left of that, a
    // 150% monitor 2880x1620 physical (1920x1080 logical) whose top is 300 physical px above the
    // 125% monitor's top. Each monitor must attach to its neighbour's physical edge.
    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "P", RawRect::new(0, 0, 1920, 1080), 96, true),
        dpi_monitor(2, "C", RawRect::new(-2400, 0, 0, 1200), 120, false),
        dpi_monitor(3, "W", RawRect::new(-5280, -300, -2400, 1320), 144, false),
    ]);
    assert_eq!(
        output_frame(&session, "C"),
        Some(Rect::new(-1920, 0, 1920, 960).unwrap())
    );
    assert_eq!(
        output_frame(&session, "W"),
        Some(Rect::new(-3840, -200, 1920, 1080).unwrap())
    );

    // Logical (-3800,-150) is 40,50 logical px inside W's frame: 60,75 physical from its origin.
    plain_window(&client, 822, 3, RawRect::new(-5280, -300, -5040, -60));
    let on_chain = request_and_read_physical(
        &client,
        &session,
        822,
        Rect::new(-3800, -150, 400, 300).unwrap(),
    );
    assert_eq!(on_chain, RawRect::new(-5220, -225, -4620, 225));
}

#[test]
fn a_corner_touching_mixed_dpi_monitor_does_not_overlap_the_primary() {
    // Primary 1920x1080 at 100% at (0,0). A 200% monitor 3840x2160 physical (1920x1080 logical)
    // touches only the primary's bottom-right corner: its logical origin is exactly (1920,1080).
    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "P", RawRect::new(0, 0, 1920, 1080), 96, true),
        dpi_monitor(2, "C", RawRect::new(1920, 1080, 5760, 3240), 192, false),
    ]);
    assert_eq!(
        output_frame(&session, "C"),
        Some(Rect::new(1920, 1080, 1920, 1080).unwrap())
    );

    // A request inside the primary, in the region a fallback offset would have overlapped.
    plain_window(&client, 823, 1, RawRect::new(1000, 600, 1200, 800));
    let on_primary = request_and_read_physical(
        &client,
        &session,
        823,
        Rect::new(1000, 600, 200, 200).unwrap(),
    );
    assert_eq!(on_primary, RawRect::new(1000, 600, 1200, 800));
}

#[test]
fn an_edge_shared_monitor_is_not_anchored_to_an_earlier_corner_contact() {
    // P 100% (0,0,1920,1080) primary; C 200% (1920,0,3840,1080) = 960x540 logical, placed before
    // B and D in (top, left) order; B 100% (0,1080,3840,2160); D 100% (3840,1080,5760,2160).
    // D shares a real edge with B and only the corner (3840,1080) with C: it must anchor to B's
    // right edge at logical (3840,1080), never to C's corner, and no two outputs may overlap.
    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "P", RawRect::new(0, 0, 1920, 1080), 96, true),
        dpi_monitor(2, "C", RawRect::new(1920, 0, 3840, 1080), 192, false),
        dpi_monitor(3, "B", RawRect::new(0, 1080, 3840, 2160), 96, false),
        dpi_monitor(4, "D", RawRect::new(3840, 1080, 5760, 2160), 96, false),
    ]);
    assert_eq!(
        output_frame(&session, "D"),
        Some(Rect::new(3840, 1080, 1920, 1080).unwrap())
    );
    let frames: Vec<(&str, Rect)> = ["P", "C", "B", "D"]
        .into_iter()
        .map(|n| (n, output_frame(&session, n).expect("frame")))
        .collect();
    for (i, (an, a)) in frames.iter().enumerate() {
        for (bn, b) in &frames[i + 1..] {
            let overlap = i64::from(a.x()) < i64::from(b.x()) + i64::from(b.width())
                && i64::from(b.x()) < i64::from(a.x()) + i64::from(a.width())
                && i64::from(a.y()) < i64::from(b.y()) + i64::from(b.height())
                && i64::from(b.y()) < i64::from(a.y()) + i64::from(a.height());
            assert!(!overlap, "{an} {a:?} overlaps {bn} {b:?}");
        }
    }

    // A request inside B stays on B (physical 3000,1200 → B is at 100%).
    plain_window(&client, 824, 3, RawRect::new(100, 1200, 300, 1300));
    let on_b = request_and_read_physical(
        &client,
        &session,
        824,
        Rect::new(3000, 1200, 200, 100).unwrap(),
    );
    assert_eq!(on_b, RawRect::new(3000, 1200, 3200, 1300));
}

#[test]
fn monitor_cache_serves_output_geometry_and_invalidates_on_display_changed() {
    use tessera_backend::facets::{OutputEnumeration, OutputGeometry};

    let (client, session) = session_with_monitors(vec![
        dpi_monitor(1, "DISPLAY1", RawRect::new(0, 0, 1920, 1080), 96, true),
        dpi_monitor(2, "DISPLAY2", RawRect::new(1920, 0, 3840, 1080), 144, false),
    ]);

    assert_eq!(client.enum_monitors_calls.load(Ordering::SeqCst), 0);

    // 1. Snapshot enumerates monitors once and populates cache.
    let snapshot = session.snapshot().expect("snapshot");
    assert_eq!(snapshot.outputs.len(), 2);
    assert_eq!(client.enum_monitors_calls.load(Ordering::SeqCst), 1);

    // 2. Querying outputs and geometry for all monitors hits the cache.
    let outputs = session.outputs().expect("outputs");
    assert_eq!(outputs.len(), 2);
    for output in &outputs {
        let _ = session.work_area(output.output).expect("work_area");
        let _ = session.scale(output.output).expect("scale");
        let _ = session
            .coordinate_space(output.output)
            .expect("coordinate_space");
    }
    assert_eq!(
        client.enum_monitors_calls.load(Ordering::SeqCst),
        1,
        "enum_monitors must be called exactly once during snapshot and subsequent geometry queries"
    );

    // 3. DisplayChanged event invalidates cache.
    client.push_event(WinEvent::DisplayChanged);
    let events = session.events().expect("events");
    assert!(events.contains(&BackendEvent::OutputsChanged));

    // Next query must trigger a re-enumeration.
    let _ = session.work_area(outputs[0].output).expect("work_area");
    assert_eq!(
        client.enum_monitors_calls.load(Ordering::SeqCst),
        2,
        "enum_monitors must be called again after DisplayChanged invalidates cache"
    );
}

// ── Adapter semantics shared with every other adapter (B15) ────────────────────────────────────

mod adapter_semantics {
    use super::*;
    use tessera_backend::facets::{OutputEnumeration, OutputGeometry, OutputId};
    use tessera_backend_test_support::contract::{
        ContractFixture, NativeFacts, chord, inspection_violations, no_display_violations,
        shortcut_violations, unreadable_frame_violations, window_state_violations,
    };
    use tessera_core::WorkspaceId;

    #[test]
    fn a_maximized_window_is_not_fullscreen_and_stays_tileable() {
        let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
        let hwnd = Hwnd::new(40);
        client.insert_window(Win32WindowRecord {
            is_maximized: true,
            ..window(40, None)
        });
        client.push_event(WinEvent::StateChanged(hwnd));

        let found = window_state_violations(&session, hwnd.to_window_id());
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn a_window_with_an_unreadable_frame_is_left_out_not_given_a_placeholder() {
        let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
        let hwnd = Hwnd::new(41);
        client.insert_window(Win32WindowRecord {
            window_rect: RawRect::new(0, 0, 0, 0),
            extended_frame_bounds: RawRect::new(0, 0, 0, 0),
            ..window(41, None)
        });

        assert_eq!(
            session.snapshot().unwrap().elsewhere,
            Known(vec![hwnd.to_window_id()])
        );
        let found =
            unreadable_frame_violations(&session, session.inspection(), hwnd.to_window_id());
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn the_shared_shortcut_contract_holds() {
        let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
        // Another application holds ctrl+alt+O (virtual key 0x4F).
        client.hotkeys.lock().unwrap().insert(900, (0x0003, 0x4F));
        let fixture = ContractFixture {
            window: Hwnd::new(42).to_window_id(),
            gone_window: Hwnd::new(999_999).to_window_id(),
            unknown_workspace: WorkspaceId::new(99),
            unknown_output: OutputId::new(99),
            occupied_chord: chord("o", true, true),
            refused_window: None,
            pick_timeout: None,
            native: NativeFacts::UNREAD,
        };
        let found = shortcut_violations(
            &tessera_backend::operation::SystemClock,
            &session,
            &session,
            &fixture,
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn the_inspection_groups_real_windows_and_invents_no_application() {
        let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
        client.insert_window(window(42, None));
        let fixture = ContractFixture {
            window: Hwnd::new(42).to_window_id(),
            gone_window: Hwnd::new(999_999).to_window_id(),
            unknown_workspace: WorkspaceId::new(99),
            unknown_output: OutputId::from_stable_key("no such output"),
            occupied_chord: chord("t", true, true),
            refused_window: None,
            pick_timeout: None,
            native: NativeFacts::UNREAD,
        };

        let found = inspection_violations(session.inspection().expect("inspection"), &fixture);
        assert!(found.is_empty(), "{found:#?}");

        let (_client, empty) = session_with_monitors(vec![fullscreen_monitor()]);
        let apps = empty
            .inspection()
            .expect("inspection")
            .apps(
                InspectionScope::All,
                &tessera_core::rules::WindowRuleSet::default(),
            )
            .map_or_else(|error| format!("{error}"), |apps| format!("{apps:?}"));
        assert!(!apps.contains("tessera-windows"), "{apps}");
    }

    #[test]
    fn a_session_without_a_monitor_fails_instead_of_inventing_a_screen() {
        let (_client, session) = session_with_monitors(Vec::new());
        let found = no_display_violations(&session, session.inspection());
        assert!(found.is_empty(), "{found:#?}");
    }

    #[test]
    fn a_space_without_a_rotation_still_reports_its_scale_and_bounds() {
        let (_client, session) = session_with_monitors(vec![fullscreen_monitor()]);
        let output = session.outputs().expect("outputs")[0].output;
        // The rotation is unknown; the rest of the space is still reported.
        let space = session
            .coordinate_space(output)
            .expect("coordinate space")
            .expect("a space");
        assert_eq!(space.rotation(), None);
        assert_eq!(space.scale(), tessera_core::geometry::RationalScale::ONE);
        assert!(space.bounds().is_some());
    }
}

/// Tiling stays off when the session omits an operation the tiling loop needs, so the Windows
/// session must declare every one of them.
#[test]
fn the_session_declares_every_operation_tiling_requires() {
    let (_client, _clock, session) = setup_test_session();
    let operations = OperationSet::served_by(&session);
    let missing: Vec<BackendOperation> = BackendOperation::TILING_REQUIRED
        .into_iter()
        .filter(|operation| !operations.contains(*operation))
        .collect();
    assert_eq!(missing, Vec::<BackendOperation>::new());
}

#[test]
fn the_inspection_facet_passes_the_contract_and_reads_real_state() {
    use tessera_backend::facets::OutputId;
    use tessera_backend_test_support::contract::{
        ContractFixture, NativeFacts, chord, inspection_violations,
    };
    use tessera_core::layout::WindowId;

    let (client, _clock, session) = setup_test_session();
    let mut second = window(2, None);
    second.class_name = "OtherClass".into();
    second.process_id = 7001;
    let mut third = window(3, None);
    third.process_id = 7000;
    client.insert_window(window(1, None));
    client.insert_window(second);
    client.insert_window(third);
    client.set_foreground(Some(Hwnd::new(2)));

    let fixture = ContractFixture {
        window: Hwnd::new(1).to_window_id(),
        gone_window: WindowId::new(99),
        unknown_workspace: WorkspaceId::new(99),
        unknown_output: OutputId::new(99),
        occupied_chord: chord("o", true, true),
        refused_window: None,
        pick_timeout: None,
        native: NativeFacts::UNREAD,
    };
    let facet = session.inspection().expect("inspection facet");
    let found = inspection_violations(facet, &fixture);
    assert!(found.is_empty(), "{found:?}");

    let rules = tessera_core::rules::WindowRuleSet::default();
    let apps = facet.apps(InspectionScope::All, &rules).expect("apps");
    assert_eq!(apps.len(), 2, "grouped by application: {apps:?}");
    assert_eq!(apps[0].windows, vec![1, 3]);

    let environment = facet.environment().expect("environment");
    assert_eq!(environment.active_window, Some(2));
    // The full monitor frame (rcMonitor, as macOS and GNOME), not the 1040-high work area.
    assert_eq!(
        environment.monitors[0].frame,
        Rect::new(0, 0, 1920, 1080).unwrap()
    );
}
#[test]
fn only_a_listed_window_of_the_apps_own_process_is_marked_own() {
    let (client, _clock, session) = setup_test_session();
    client.insert_window(window(9, None));
    client.insert_window(Win32WindowRecord {
        process_id: 7001,
        ..window(10, None)
    });
    session.snapshot().expect("snapshot");

    let own = |hwnd| {
        session
            .window_metadata(Hwnd::new(hwnd).to_window_id(), Some(7000))
            .expect("metadata")
            .expect("a listed window can be read")
            .own_process
            .is_known_true()
    };
    assert!(own(9));
    assert!(!own(10));
}

/// The click-to-pick facet over the fake client (the real hooks need a Windows desktop).
mod picking {
    use std::time::Duration;

    use tessera_backend::PickerFacet;
    use tessera_backend::facets::OutputId;
    use tessera_backend::timing::PICK_TIMEOUT;
    use tessera_backend_test_support::contract::{
        ContractFixture, NativeFacts, chord, picker_violations,
    };

    use super::*;

    /// Whether the session's wake event is signaled right now (it auto-resets, so the probe
    /// consumes the signal the rule is about to check).
    #[cfg(windows)]
    fn readiness() -> Option<tessera_backend_test_support::contract::Readiness> {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::WaitForSingleObject;

        Some(|wake| {
            // SAFETY: the descriptor borrows the session's live event handle.
            unsafe { WaitForSingleObject(HANDLE(wake.as_raw_handle()), 0) == WAIT_OBJECT_0 }
        })
    }

    /// Off Windows the session has no descriptor, so the caller polls and the rule passes.
    #[cfg(not(windows))]
    fn readiness() -> Option<tessera_backend_test_support::contract::Readiness> {
        None
    }

    fn picks(session: &WindowsUser32Session<FakeWin32Client>) -> Vec<BackendEvent> {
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

    fn picker(session: &WindowsUser32Session<FakeWin32Client>) -> &dyn PickerFacet {
        session.picker().expect("the fake client picks")
    }

    #[test]
    fn a_click_on_a_listed_window_ends_the_pick_with_that_window() {
        let (client, _clock, session) = setup_test_session();
        client.insert_window(window(9, None));
        picker(&session).begin_pick().expect("begin");
        picker(&session)
            .begin_pick()
            .expect("a second begin changes nothing");

        assert!(client.end_pick(Some(Hwnd::new(9))));

        assert_eq!(
            picks(&session),
            [BackendEvent::WindowPicked {
                window: Hwnd::new(9).to_window_id()
            }]
        );
        let meta = session
            .window_metadata(Hwnd::new(9).to_window_id(), None)
            .expect("metadata")
            .expect("the picked window can be read");
        assert_eq!(
            (meta.title.as_str(), meta.class.as_str()),
            ("App", "AppClass")
        );
        assert!(
            session
                .window_metadata(Hwnd::new(9).to_window_id(), Some(7000))
                .unwrap()
                .unwrap()
                .own_process
                .is_known_true()
        );
    }

    #[test]
    fn a_click_on_no_listed_window_or_an_unlisted_one_is_a_cancelled_pick() {
        let (client, _clock, session) = setup_test_session();
        client.insert_window(Win32WindowRecord {
            is_visible: false,
            ..window(8, None)
        });
        for clicked in [None, Some(Hwnd::new(7)), Some(Hwnd::new(8))] {
            picker(&session).begin_pick().expect("begin");
            assert!(client.end_pick(clicked));
            assert_eq!(
                picks(&session),
                [BackendEvent::PickCancelled],
                "{clicked:?}"
            );
        }
    }

    #[test]
    fn a_cancel_ends_the_pick_once_and_an_idle_cancel_reports_nothing() {
        let (_client, _clock, session) = setup_test_session();
        picker(&session).begin_pick().expect("begin");
        picker(&session).cancel_pick().expect("cancel");
        assert_eq!(picks(&session), [BackendEvent::PickCancelled]);

        picker(&session)
            .cancel_pick()
            .expect("an idle cancel changes nothing");
        assert!(picks(&session).is_empty());
    }

    #[test]
    fn an_unanswered_pick_gives_up_at_its_deadline_and_a_late_click_is_ignored() {
        let (client, clock, session) = setup_test_session();
        client.insert_window(window(9, None));
        picker(&session).begin_pick().expect("begin");

        clock.advance(PICK_TIMEOUT - Duration::from_secs(1));
        assert!(picks(&session).is_empty(), "still waiting");
        clock.advance(Duration::from_secs(2));
        assert_eq!(picks(&session), [BackendEvent::PickCancelled]);

        // The click that raced the deadline reaches the queue after the pick ended.
        client.push_event(WinEvent::PickEnded(Some(Hwnd::new(9))));
        assert!(picks(&session).is_empty(), "one event per pick");
    }

    #[test]
    fn an_expired_pick_then_explicit_cancel_still_reports_one_terminal_event() {
        let (client, clock, session) = setup_test_session();
        picker(&session).begin_pick().expect("begin");
        assert!(client.pick_running.load(Ordering::SeqCst));

        clock.advance(PICK_TIMEOUT + Duration::from_secs(1));
        assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
        assert!(!client.pick_running.load(Ordering::SeqCst));

        picker(&session)
            .cancel_pick()
            .expect("cancel after timeout");
        assert!(picks(&session).is_empty());
    }

    #[test]
    fn a_click_before_the_deadline_wins_over_the_deadline() {
        let (client, clock, session) = setup_test_session();
        client.insert_window(window(9, None));
        picker(&session).begin_pick().expect("begin");
        client.end_pick(Some(Hwnd::new(9)));
        clock.advance(PICK_TIMEOUT + Duration::from_secs(1));

        assert_eq!(
            picks(&session),
            [BackendEvent::WindowPicked {
                window: Hwnd::new(9).to_window_id()
            }]
        );
    }

    #[test]
    fn an_overflowed_event_queue_leaves_the_pick_to_end_once_through_the_client() {
        let (client, _clock, session) = setup_test_session();
        picker(&session).begin_pick().expect("begin");
        client.push_event(WinEvent::Lost);

        // The client still answers: it ends its pick, and that end is the one event.
        let first = picks(&session);
        let second = picks(&session);
        assert_eq!(
            first.into_iter().chain(second).collect::<Vec<_>>(),
            [BackendEvent::PickCancelled]
        );
        assert!(picks(&session).is_empty());
    }

    #[test]
    fn a_failed_cancel_does_not_report_a_terminal_event_while_capture_may_remain() {
        let (client, clock, session) = setup_test_session();
        picker(&session).begin_pick().expect("begin");
        client.pick_cancel_fails.store(true, Ordering::SeqCst);
        clock.advance(PICK_TIMEOUT + Duration::from_secs(1));

        assert!(session.events().is_err());
        assert!(client.pick_running.load(Ordering::SeqCst));

        client.pick_cancel_fails.store(false, Ordering::SeqCst);
        assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
        assert!(!client.pick_running.load(Ordering::SeqCst));
        assert!(picks(&session).is_empty());
    }

    #[test]
    fn a_lost_event_reports_cancellation_after_the_client_releases_capture() {
        let (client, _clock, session) = setup_test_session();
        picker(&session).begin_pick().expect("begin");
        client.push_event(WinEvent::Lost);

        assert_eq!(picks(&session), [BackendEvent::PickCancelled]);
        assert!(!client.pick_running.load(Ordering::SeqCst));
        assert!(picks(&session).is_empty());
    }

    #[test]
    fn a_pick_the_system_refuses_is_an_error_without_an_event() {
        let (client, _clock, session) = setup_test_session();
        client.pick_refused.store(true, Ordering::SeqCst);
        let refused = picker(&session).begin_pick();
        assert!(
            matches!(refused, Err(ref error) if !matches!(error, BackendError::UnsupportedOperation { .. })),
            "{refused:?}"
        );
        assert!(picks(&session).is_empty());

        client.pick_refused.store(false, Ordering::SeqCst);
        picker(&session)
            .begin_pick()
            .expect("the refusal left no pick behind");
    }

    #[test]
    fn a_client_without_a_pick_exposes_no_picker_and_does_not_declare_it() {
        let client = Arc::new(FakeWin32Client::new());
        client.pick_unsupported.store(true, Ordering::SeqCst);
        let session = WindowsUser32Session::new(client, Arc::new(FakeClock::default()));

        assert!(session.picker().is_none());
        assert!(!OperationSet::served_by(&session).contains(BackendOperation::WindowPick));
        let (_client, _clock, with_pick) = setup_test_session();
        assert!(OperationSet::served_by(&with_pick).contains(BackendOperation::WindowPick));
    }

    #[test]
    fn the_shared_picker_contract_holds() {
        let (_client, _clock, session) = setup_test_session();
        let fixture = ContractFixture {
            window: Hwnd::new(1).to_window_id(),
            gone_window: Hwnd::new(999_999).to_window_id(),
            unknown_workspace: WorkspaceId::new(99),
            unknown_output: OutputId::new(99),
            occupied_chord: chord("o", true, true),
            refused_window: None,
            pick_timeout: None,
            native: NativeFacts::UNREAD,
        };
        let found = picker_violations(picker(&session), &session, readiness(), &fixture);
        assert!(found.is_empty(), "{found:?}");
    }
}

#[test]
fn transient_ticks_reuse_the_snapshot_while_structural_ticks_reread() {
    let (client, _clock, session) = setup_test_session();
    // The hook thread would wake the loop: the session installs its signal on the client.
    assert!(client.waker_installed.load(Ordering::SeqCst));
    let enumerations = || client.enum_windows_calls.load(Ordering::SeqCst);

    // The first tick reads the ground truth even with an empty queue, in case a hook event
    // was missed.
    session.tick().expect("first tick");
    assert_eq!(enumerations(), 1);

    // Transient ticks reuse the snapshot: no `EnumWindows` walk for a hotkey.
    GlobalHotkeyRegister::register(&session, &[chord("j", ShortcutAction::FocusMain)])
        .expect("register");
    let id = *client.hotkeys.lock().unwrap().keys().next().expect("id");
    client.push_event(WinEvent::Hotkey(id));
    session.tick().expect("hotkey tick");
    client.push_event(WinEvent::Hotkey(id));
    session.tick().expect("hotkey tick");
    assert_eq!(enumerations(), 1);

    // A structural tick re-reads.
    let hwnd = Hwnd::new(77);
    let rect = RawRect::new(10, 20, 410, 320);
    client.insert_window(Win32WindowRecord {
        hwnd,
        title: "Cached".into(),
        class_name: "CachedClass".into(),
        process_id: 7000,
        is_visible: true,
        is_minimized: false,
        is_maximized: false,
        window_rect: rect,
        extended_frame_bounds: rect,
        desktop_id: Known(None),
        monitor_id: 1,
    });
    client.push_event(WinEvent::Created(hwnd));
    session.tick().expect("created tick");
    assert_eq!(enumerations(), 2);

    // A deadline-due order re-reads even for transient events.
    client.push_event(WinEvent::Hotkey(id));
    session.tick_fresh().expect("fresh tick");
    assert_eq!(enumerations(), 3);
}

// ── Real fullscreen: a borderless window covering its monitor ────────────────

/// The single 1080p monitor the fullscreen tests cover.
fn fullscreen_monitor() -> MonitorInfoRecord {
    dpi_monitor(1, "DISPLAY1", RawRect::new(0, 0, 1920, 1080), 96, true)
}

/// The probe and the session agree the adapter places real fullscreen.
#[test]
fn real_fullscreen_is_advertised_and_exposed() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    assert!(OperationSet::served_by(&session).contains(BackendOperation::WindowFullscreen));
    session.window_fullscreen().expect("exposed");
    let _ = client;
}

/// Entering strips the decorations and covers the whole monitor, taskbar
/// included; the snapshot reports fullscreen, never maximized-as-fullscreen.
#[test]
fn entering_fullscreen_strips_decorations_and_covers_the_monitor() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 50, 1, RawRect::new(100, 100, 500, 400));

    let outcome = session
        .window_fullscreen()
        .expect("exposed")
        .set_fullscreen(Hwnd::new(50).to_window_id(), true)
        .expect("enter");
    let applied = match outcome {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("expected Applied, got {other:?}"),
    };
    assert_eq!(applied.status, RequestStatus::Executed);
    assert_eq!(
        client.window_style(Hwnd::new(50)).expect("style"),
        BORDERLESS_STYLE
    );
    let frame = client
        .windows
        .lock()
        .unwrap()
        .get(&Hwnd::new(50))
        .cloned()
        .expect("listed")
        .extended_frame_bounds;
    assert_eq!(frame, RawRect::new(0, 0, 1920, 1080));

    let snapshot = session.snapshot().expect("snapshot");
    let info = snapshot
        .window(Hwnd::new(50).to_window_id())
        .expect("listed");
    assert_eq!(info.state.fullscreen, Known(true));
    assert_eq!(info.state.maximized, Known(false));
}

/// A window the user made fullscreen itself (borderless, covering its monitor) reads
/// fullscreen in the listing and in its state-change event; a decorated window covering
/// the same rect does not.
#[test]
fn a_users_own_borderless_monitor_covering_window_reads_fullscreen() {
    let monitor = RawRect::new(0, 0, 1920, 1080);
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 60, 1, monitor);
    plain_window(&client, 61, 1, monitor);
    client
        .set_window_style(Hwnd::new(60), BORDERLESS_STYLE)
        .expect("style");

    let snapshot = session.snapshot().expect("snapshot");
    for (id, fullscreen) in [(60, true), (61, false)] {
        let info = snapshot
            .window(Hwnd::new(id).to_window_id())
            .expect("listed");
        assert_eq!(info.state.fullscreen, Known(fullscreen), "window {id}");
        assert_eq!(info.state.maximized, Known(false), "window {id}");
    }

    client.push_event(WinEvent::StateChanged(Hwnd::new(60)));
    let events = session.events().expect("events");
    let state = events
        .iter()
        .find_map(|event| match event {
            BackendEvent::WindowStateChanged { state, .. } => Some(*state),
            _ => None,
        })
        .expect("state change");
    assert_eq!(state.fullscreen, Known(true));
}

/// A maximized window is restored first: it would ignore the frame it is given.
#[test]
fn entering_fullscreen_restores_a_maximized_window_first() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    client.insert_window(Win32WindowRecord {
        is_maximized: true,
        ..window(51, None)
    });

    session
        .window_fullscreen()
        .expect("exposed")
        .set_fullscreen(Hwnd::new(51).to_window_id(), true)
        .expect("enter");
    assert_eq!(
        client.window_style(Hwnd::new(51)).expect("style"),
        BORDERLESS_STYLE
    );
    let frame = client
        .windows
        .lock()
        .unwrap()
        .get(&Hwnd::new(51))
        .cloned()
        .expect("listed")
        .extended_frame_bounds;
    assert_eq!(frame, RawRect::new(0, 0, 1920, 1080));
}

/// Entering twice keeps the mode and reports the second request as satisfied.
#[test]
fn entering_fullscreen_twice_is_noop() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 52, 1, RawRect::new(100, 100, 500, 400));
    let facet = session.window_fullscreen().expect("exposed");
    facet
        .set_fullscreen(Hwnd::new(52).to_window_id(), true)
        .expect("enter");
    let outcome = facet
        .set_fullscreen(Hwnd::new(52).to_window_id(), true)
        .expect("re-enter");
    match outcome {
        OperationResult::Applied {
            observed:
                WindowStateOutcome {
                    status: RequestStatus::NoOp,
                    ..
                },
            ..
        } => {}
        other => panic!("expected Applied NoOp, got {other:?}"),
    }
    let _ = client;
}

/// Leaving restores the saved style; the snapshot stops reporting fullscreen.
#[test]
fn leaving_fullscreen_restores_the_saved_style() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 53, 1, RawRect::new(100, 100, 500, 400));
    let facet = session.window_fullscreen().expect("exposed");
    facet
        .set_fullscreen(Hwnd::new(53).to_window_id(), true)
        .expect("enter");
    let outcome = facet
        .set_fullscreen(Hwnd::new(53).to_window_id(), false)
        .expect("exit");
    assert!(matches!(
        outcome,
        OperationResult::Applied {
            observed: WindowStateOutcome {
                status: RequestStatus::Executed,
                ..
            },
            ..
        }
    ));
    assert_eq!(
        client.window_style(Hwnd::new(53)).expect("style"),
        OVERLAPPED_STYLE
    );
    let snapshot = session.snapshot().expect("snapshot");
    let info = snapshot
        .window(Hwnd::new(53).to_window_id())
        .expect("listed");
    assert_eq!(info.state.fullscreen, Known(false));
}

/// A window that keeps its style after the write is not reported in the mode: the reread
/// decides, never the write.
#[test]
fn a_fullscreen_the_window_did_not_take_is_unconfirmed() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 56, 1, RawRect::new(100, 100, 500, 400));
    client.ignore_style_writes.store(true, Ordering::SeqCst);
    let outcome = session
        .window_fullscreen()
        .expect("exposed")
        .set_fullscreen(Hwnd::new(56).to_window_id(), true)
        .expect("enter");
    assert_eq!(outcome, OperationResult::unconfirmed());
}

/// A leave the window did not take keeps the saved style, so asking again restores it.
#[test]
fn a_leave_the_window_did_not_take_can_be_asked_again() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 57, 1, RawRect::new(100, 100, 500, 400));
    let facet = session.window_fullscreen().expect("exposed");
    let window = Hwnd::new(57).to_window_id();
    facet.set_fullscreen(window, true).expect("enter");

    client.ignore_style_writes.store(true, Ordering::SeqCst);
    let ignored = facet.set_fullscreen(window, false).expect("exit ignored");
    assert_eq!(ignored, OperationResult::unconfirmed());

    client.ignore_style_writes.store(false, Ordering::SeqCst);
    let retried = facet.set_fullscreen(window, false).expect("exit again");
    assert!(
        matches!(
            retried,
            OperationResult::Applied {
                observed: WindowStateOutcome {
                    status: RequestStatus::Executed,
                    ..
                },
                ..
            }
        ),
        "got {retried:?}"
    );
    assert_eq!(
        client.window_style(Hwnd::new(57)).expect("style"),
        OVERLAPPED_STYLE
    );
}

/// Leaving without entering has nothing to restore and changes nothing.
#[test]
fn leaving_fullscreen_without_entering_is_noop() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 54, 1, RawRect::new(100, 100, 500, 400));
    let calls = client
        .set_window_pos_calls
        .load(std::sync::atomic::Ordering::SeqCst);
    let outcome = session
        .window_fullscreen()
        .expect("exposed")
        .set_fullscreen(Hwnd::new(54).to_window_id(), false)
        .expect("exit");
    assert!(matches!(
        outcome,
        OperationResult::Applied {
            observed: WindowStateOutcome {
                status: RequestStatus::NoOp,
                ..
            },
            ..
        }
    ));
    assert_eq!(
        client
            .set_window_pos_calls
            .load(std::sync::atomic::Ordering::SeqCst),
        calls
    );
}

/// A window that stopped answering is refused, never reported applied.
#[test]
fn a_hung_fullscreen_request_is_refused_not_applied() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 55, 1, RawRect::new(100, 100, 500, 400));
    client.hung.lock().unwrap().insert(Hwnd::new(55));
    let outcome = session
        .window_fullscreen()
        .expect("exposed")
        .set_fullscreen(Hwnd::new(55).to_window_id(), true)
        .expect("judged");
    assert!(matches!(outcome, OperationResult::Denied { .. }));
}

/// An elevated window refuses the style change: the mode is not reported applied.
#[test]
fn an_elevated_fullscreen_request_is_not_applied() {
    let (client, session) = session_with_monitors(vec![fullscreen_monitor()]);
    plain_window(&client, 56, 1, RawRect::new(100, 100, 500, 400));
    client.elevated.lock().unwrap().insert(Hwnd::new(56));
    let outcome = session
        .window_fullscreen()
        .expect("exposed")
        .set_fullscreen(Hwnd::new(56).to_window_id(), true)
        .expect("judged");
    assert!(matches!(
        outcome,
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
            ..
        }
    ));
}

// ── Monitor names: the display name a person knows, keyed by the device name ─────────────

fn named_monitor(device: &str, friendly: Option<&str>) -> MonitorInfoRecord {
    MonitorInfoRecord {
        edid: None,
        friendly_name: friendly.map(str::to_owned),
        ..dpi_monitor(1, device, RawRect::new(0, 0, 1920, 1080), 96, true)
    }
}

#[test]
fn an_output_is_named_by_its_display_and_stored_by_its_device() {
    use tessera_backend::facets::{OutputEnumeration, OutputId};
    let (_client, session) =
        session_with_monitors(vec![named_monitor(r"\\.\DISPLAY1", Some("DELL U2720Q"))]);

    let output = session.outputs().expect("outputs").remove(0);

    assert_eq!(output.name, "DELL U2720Q");
    assert_eq!(output.output, OutputId::from_stable_key(r"\\.\DISPLAY1"));
    let handle = session.output_handle(output.output).expect("a handle");
    assert_eq!(handle.handle, r"\\.\DISPLAY1");
    assert!(handle.older_keys.is_empty());
}

#[test]
fn an_output_without_a_display_name_is_named_by_its_device_alone() {
    use tessera_backend::facets::OutputEnumeration;
    let (_client, session) = session_with_monitors(vec![named_monitor(r"\\.\DISPLAY2", None)]);

    let output = session.outputs().expect("outputs").remove(0);

    assert_eq!(output.name, "DISPLAY2");
    assert_eq!(
        session
            .output_handle(output.output)
            .map(|handle| handle.handle),
        Some(r"\\.\DISPLAY2".to_owned())
    );
}

#[test]
fn elsewhere_tracks_cloaked_destroyed_and_unknown_windows() {
    let (client, _, session) = setup_test_session();
    let handle = Hwnd::new(444);
    let id = handle.to_window_id();
    let desktop = DesktopGuid::new([2; 16]);
    client.insert_window(window(1, Some(DesktopGuid::new([1; 16]))));
    client.set_foreground(Some(Hwnd::new(1)));
    client.insert_window(window(handle.raw(), Some(desktop)));
    let visible = session.snapshot().unwrap();
    let workspace = session.get_or_register_desktop(desktop);
    assert!(visible.window(id).is_some());
    assert_eq!(visible.elsewhere, Known(vec![]));

    client
        .windows
        .lock()
        .unwrap()
        .get_mut(&handle)
        .unwrap()
        .is_visible = false;
    let cloaked = session.snapshot().unwrap();
    assert!(cloaked.window(id).is_none());
    assert_eq!(cloaked.elsewhere, Known(vec![id]));
    assert!(cloaked.workspaces.contains(&workspace));

    client.windows.lock().unwrap().remove(&handle);
    let destroyed = session.snapshot().unwrap();
    assert!(destroyed.window(id).is_none());
    assert_eq!(destroyed.elsewhere, Known(vec![]));
    client.desktop_read_failed.store(true, Ordering::Relaxed);
    assert_eq!(
        session.snapshot().unwrap().elsewhere,
        Unknown(Unobserved::Unread)
    );
}

#[test]
fn an_unread_desktop_does_not_erase_a_cloaked_windows_place() {
    let (client, _, session) = setup_test_session();
    client.insert_window(window(1, Some(DesktopGuid::new([1; 16]))));
    let other = DesktopGuid::new([2; 16]);
    let workspace = session.get_or_register_desktop(other);
    client.insert_window(Win32WindowRecord {
        is_visible: false,
        desktop_id: Unknown(Unobserved::Unread),
        ..window(2, None)
    });
    let snapshot = session.snapshot().unwrap();
    assert_eq!(snapshot.elsewhere, Unknown(Unobserved::Unread));
    assert!(snapshot.workspaces.contains(&workspace));
}

#[test]
fn a_window_that_shows_again_during_the_read_stays_open() {
    let (client, _, session) = setup_test_session();
    let handle = Hwnd::new(444);
    let id = handle.to_window_id();
    client.hidden.lock().unwrap().push(handle);
    session.snapshot().unwrap();

    // It is in neither list of this read.
    client.hidden.lock().unwrap().clear();
    client.unlisted.lock().unwrap().push(handle);
    assert_eq!(session.snapshot().unwrap().elsewhere, Known(vec![id]));

    client.unlisted.lock().unwrap().clear();
    client.insert_window(Win32WindowRecord {
        hwnd: handle,
        ..window(0, None)
    });
    let shown = session.snapshot().unwrap();
    assert!(shown.window(id).is_some());
    assert_eq!(shown.elsewhere, Known(vec![]));

    client.windows.lock().unwrap().clear();
    assert_eq!(session.snapshot().unwrap().elsewhere, Known(vec![]));
}

/// `unread`: the system did not say in the read before which windows are on other desktops.
#[test]
fn a_shown_window_that_hides_and_shows_again_stays_open() {
    for unread in [false, true] {
        let (client, _, session) = setup_test_session();
        let shown = Win32WindowRecord {
            hwnd: Hwnd::new(444),
            ..window(0, None)
        };
        let id = shown.hwnd.to_window_id();
        client.insert_window(shown.clone());
        client.desktop_read_failed.store(unread, Ordering::Relaxed);
        assert!(session.snapshot().unwrap().window(id).is_some());

        // It is in neither list, for one read or for as long as its program hides it.
        client.desktop_read_failed.store(false, Ordering::Relaxed);
        client.windows.lock().unwrap().remove(&shown.hwnd);
        client.unlisted.lock().unwrap().push(shown.hwnd);
        for _ in 0..2 {
            assert_eq!(session.snapshot().unwrap().elsewhere, Known(vec![id]));
        }

        client.unlisted.lock().unwrap().clear();
        assert_eq!(session.snapshot().unwrap().elsewhere, Known(vec![]));
    }
}
