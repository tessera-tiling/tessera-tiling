// SPDX-License-Identifier: GPL-3.0-or-later
//! The macOS global-hotkey facet against the mock Carbon registrar.
//!
//! Proven here: the shared shortcut contract (occupied chords are reported, never stolen;
//! duplicates are reported; a release releases), re-registration replaces the held set, a press
//! queues `ShortcutTriggered` and wakes the loop, and the operations are advertised only when a
//! registrar exists. The real `RegisterEventHotKey` is exercised by the ignored smoke test in
//! `macos_hotkeys_live.rs`.

use std::sync::Arc;

use tessera_backend::WindowId;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::facets::{
    BindingOwner, ConflictDetection, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, KeyChord, Modifiers, OutputId,
    ShortcutAction, UnresolvedReason,
};
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::{BackendEvent, SessionDriver};
use tessera_backend_macos::MacOsAxSession;
use tessera_backend_macos::adapter::{MacOsFeatures, macos_supported_operations};
use tessera_backend_macos::hotkeys::{
    CMD_KEY, CONTROL_KEY, KeyboardLayout, OPTION_KEY, SystemHotkey, carbon_chord,
};
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_test_support::contract::{
    ContractFixture, NativeFacts, chord, shortcut_violations,
};
use tessera_core::WorkspaceId;

// The parent target provides the shared helper module.
use crate::common;

#[test]
fn fixed_control_keys_use_the_carbon_keycodes_from_test_support() {
    assert_eq!(
        tessera_backend_macos::hotkeys::key_for_name("Escape").map(|key| key.code),
        Some(common::ESCAPE_KEYCODE)
    );
    assert_eq!(
        tessera_backend_macos::hotkeys::key_for_name("Return").map(|key| key.code),
        Some(common::RETURN_KEYCODE)
    );
}

fn binding(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: chord(key, true, true),
        action,
    }
}

fn carbon(key: &str) -> (u32, u32) {
    carbon_chord(&chord(key, true, true), None).expect("resolvable chord")
}

fn session() -> (Arc<MockAxClient>, MacOsAxSession<MockAxClient>) {
    let client = Arc::new(MockAxClient::new());
    let session = MacOsAxSession::new(Arc::clone(&client));
    (client, session)
}

fn register(
    session: &MacOsAxSession<MockAxClient>,
    bindings: &[KeyBinding],
) -> HotkeyRegisterOutcome {
    match session.register(bindings).expect("register") {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("register was not applied: {other:?}"),
    }
}

#[test]
fn the_shared_shortcut_contract_holds() {
    let (client, session) = session();
    let occupied: KeyChord = chord("o", true, true);
    let (code, mods) = carbon_chord(&occupied, None).expect("occupied chord resolves");
    client.set_hotkey_taken(code, mods);
    let fixture = ContractFixture {
        window: WindowId::new(1),
        gone_window: WindowId::new(2),
        unknown_workspace: WorkspaceId::new(99),
        unknown_output: OutputId::new(99),
        occupied_chord: occupied,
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
    assert!(client.live_hotkeys().is_empty());
}

#[test]
fn a_press_queues_the_action_and_wakes_the_loop() {
    let (client, session) = session();
    let outcome = register(&session, &[binding("j", ShortcutAction::FocusClockwise)]);
    assert!(outcome.is_executed() && outcome.collisions().is_empty());
    let (code, mods) = carbon("j");
    assert_eq!(client.live_hotkeys(), vec![(code, mods)]);
    assert_eq!(
        mods,
        CONTROL_KEY | OPTION_KEY,
        "ctrl+alt = control + option bits"
    );

    assert!(client.press_hotkey(code, mods));
    let events = session.events().expect("events");
    assert!(
        events.contains(&BackendEvent::ShortcutTriggered(
            ShortcutAction::FocusClockwise
        )),
        "{events:?}"
    );
    // Drained: a second poll reports nothing more.
    assert!(
        !session
            .events()
            .expect("events")
            .iter()
            .any(|e| matches!(e, BackendEvent::ShortcutTriggered(_)))
    );
}

#[cfg(unix)]
#[test]
fn a_press_makes_the_wake_fd_readable() {
    use std::io::Read;
    use std::os::fd::AsFd;
    let (client, session) = session();
    register(&session, &[binding("j", ShortcutAction::FocusClockwise)]);
    let fd = session
        .wake_fd()
        .expect("a hotkey-capable session exposes a wake fd without an observer");
    let mut stream =
        std::os::unix::net::UnixStream::from(fd.as_fd().try_clone_to_owned().expect("dup"));
    stream.set_nonblocking(true).expect("nonblocking");
    let (code, mods) = carbon("j");
    assert!(client.press_hotkey(code, mods));
    let mut byte = [0_u8; 1];
    assert_eq!(stream.read(&mut byte).expect("woken"), 1);
}

#[test]
fn registering_again_replaces_the_held_chords_and_unregister_releases_them() {
    let (client, session) = session();
    register(
        &session,
        &[
            binding("j", ShortcutAction::FocusClockwise),
            binding("k", ShortcutAction::FocusCounterClockwise),
        ],
    );
    assert_eq!(client.live_hotkeys().len(), 2);

    register(&session, &[binding("k", ShortcutAction::SwapMain)]);
    assert_eq!(client.live_hotkeys(), vec![carbon("k")]);
    let (code, mods) = carbon("k");
    assert!(client.press_hotkey(code, mods));
    assert!(
        session
            .events()
            .expect("events")
            .contains(&BackendEvent::ShortcutTriggered(ShortcutAction::SwapMain)),
        "the replaced binding's action must not fire"
    );

    let released = match session.unregister().expect("unregister") {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("{other:?}"),
    };
    assert_eq!(released, HotkeyUnregisterOutcome::Executed);
    assert!(client.live_hotkeys().is_empty());
    let again = match session.unregister().expect("unregister") {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("{other:?}"),
    };
    assert_eq!(again, HotkeyUnregisterOutcome::NoOp);
}
#[test]
fn unregister_failure_restores_the_session_hotkey_list() {
    let (client, session) = session();
    register(&session, &[binding("j", ShortcutAction::FocusMain)]);
    assert_eq!(client.live_hotkeys().len(), 1);

    client.set_fail_unregister_hotkey(true);
    let error = session.unregister();
    assert!(error.is_err());

    client.set_fail_unregister_hotkey(false);
    let result = session.unregister().expect("retry unregister");
    assert_eq!(result.observed(), Some(&HotkeyUnregisterOutcome::Executed));
    assert!(client.live_hotkeys().is_empty());
}

#[test]
fn chords_that_cannot_be_taken_are_typed_collisions() {
    let (client, session) = session();
    let (code, mods) = carbon("o");
    client.set_hotkey_taken(code, mods);
    let taken = binding("o", ShortcutAction::ToggleFloat);
    let unmapped = binding("nonsense", ShortcutAction::SwapMain);
    let bare = KeyBinding {
        chord: KeyChord {
            key: "j".to_owned(),
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::NONE
            },
        },
        action: ShortcutAction::FocusClockwise,
    };
    let enter = binding("enter", ShortcutAction::CycleLayoutForward);
    let return_again = binding("Return", ShortcutAction::CycleLayoutBackward);

    let outcome = register(
        &session,
        &[
            taken.clone(),
            unmapped.clone(),
            bare.clone(),
            enter.clone(),
            return_again.clone(),
        ],
    );
    assert!(outcome.is_executed(), "one chord went live");
    let owners: Vec<_> = outcome
        .collisions()
        .iter()
        .map(|c| (c.binding.clone(), c.owner.clone()))
        .collect();
    assert_eq!(
        owners,
        vec![
            (taken, BindingOwner::occupied(None)),
            (
                unmapped,
                BindingOwner::Unresolved {
                    reason: UnresolvedReason::KeysymUnmapped
                }
            ),
            (
                bare,
                BindingOwner::Unresolved {
                    reason: UnresolvedReason::UnmodifiedTextKey
                }
            ),
            // `enter` and `Return` are one key.
            (return_again, BindingOwner::Duplicate),
        ]
    );
    assert_eq!(client.live_hotkeys(), vec![carbon("enter")]);

    // Every chord collided and none went live: nothing changed.
    let none_live = register(&session, &[binding("o", ShortcutAction::ToggleFloat)]);
    assert!(none_live.is_noop());
    assert!(client.live_hotkeys().is_empty());
}

#[test]
fn dropping_the_session_releases_every_chord() {
    let (client, session) = session();
    register(&session, &[binding("j", ShortcutAction::FocusClockwise)]);
    assert_eq!(client.live_hotkeys().len(), 1);
    drop(session);
    assert!(client.live_hotkeys().is_empty());
}

/// ANSI `kVK_ANSI_J` and the code that types `j` on a Dvorak-like layout.
const ANSI_J: u32 = 0x26;
const DVORAK_J: u32 = 0x08;

fn dvorak() -> KeyboardLayout {
    KeyboardLayout::from_translations(|code, shift| {
        let typed = match code {
            DVORAK_J => 'j',
            ANSI_J => 'h',
            _ => return None,
        };
        Some(if shift {
            typed.to_ascii_uppercase()
        } else {
            typed
        })
    })
}

/// The bit `CopySymbolicHotKeys` sets on arrow and function keys; it is no modifier.
const NON_MODIFIER_FLAG: u32 = 0x20000;

#[test]
fn the_chords_the_os_reserves_are_system_collisions() {
    let (client, session) = session();
    // Cmd+Space (Spotlight) arrives with the extra bits CopySymbolicHotKeys sets.
    client.set_system_hotkeys(Some(vec![SystemHotkey::new(
        0x31,
        CMD_KEY | NON_MODIFIER_FLAG,
    )]));
    let spotlight = KeyBinding {
        chord: KeyChord {
            key: "space".to_owned(),
            modifiers: Modifiers {
                super_key: true,
                ..Modifiers::NONE
            },
        },
        action: ShortcutAction::ToggleFloat,
    };
    let free = binding("j", ShortcutAction::FocusClockwise);
    let outcome = register(&session, &[spotlight.clone(), free]);
    assert_eq!(
        outcome
            .collisions()
            .iter()
            .map(|c| (c.binding.clone(), c.owner.clone()))
            .collect::<Vec<_>>(),
        vec![(spotlight, BindingOwner::System)]
    );
    assert_eq!(client.live_hotkeys().len(), 1, "the free chord went live");
    assert_eq!(
        session.conflict_detection(),
        ConflictDetection::Authoritative
    );

    // Unreadable system list: nothing is known, nothing is refused.
    client.set_system_hotkeys(None);
    assert_eq!(session.conflict_detection(), ConflictDetection::None);
}

#[test]
fn chords_follow_the_active_keyboard_layout() {
    let (client, session) = session();
    client.set_keyboard_layout(Some(dvorak()));
    register(&session, &[binding("j", ShortcutAction::FocusClockwise)]);
    assert_eq!(client.live_hotkeys(), vec![(DVORAK_J, carbon("j").1)]);

    // A character the layout lacks is a typed collision, not a wrong key.
    let outcome = register(
        &session,
        &[binding("k", ShortcutAction::FocusCounterClockwise)],
    );
    assert_eq!(
        outcome.collisions()[0].owner,
        BindingOwner::Unresolved {
            reason: UnresolvedReason::KeyNotInLayout
        }
    );

    // No readable layout: the ANSI position.
    client.set_keyboard_layout(None);
    register(&session, &[binding("j", ShortcutAction::FocusClockwise)]);
    assert_eq!(client.live_hotkeys(), vec![(ANSI_J, carbon("j").1)]);
}

#[test]
fn a_layout_switch_queues_keyboard_layout_changed_and_wakes() {
    let (client, session) = session();
    assert!(client.is_watching_keyboard_layout());
    client.change_keyboard_layout(Some(dvorak()));
    let events = session.events().expect("events");
    assert!(
        events.contains(&BackendEvent::KeyboardLayoutChanged),
        "{events:?}"
    );
    drop(session);
    assert!(!client.is_watching_keyboard_layout());
}

#[test]
fn the_operations_are_served_and_advertised_only_with_a_registrar() {
    let (_, with) = session();
    assert!(with.hotkey_register().is_some() && with.hotkey_unregister().is_some());
    let none = MacOsAxSession::new(Arc::new(MockAxClient::without_hotkeys()));
    assert!(none.hotkey_register().is_none() && none.hotkey_unregister().is_none());

    // Carbon hotkeys need no TCC grant: advertised untrusted too, absent without a registrar.
    for trusted in [false, true] {
        let with = |hotkeys| MacOsFeatures {
            trusted,
            observes: false,
            hotkeys,
            pick: false,
            pointer: false,
        };
        let on = macos_supported_operations(with(true));
        let off = macos_supported_operations(with(false));
        for op in [
            BackendOperation::GlobalHotkeyRegister,
            BackendOperation::GlobalHotkeyUnregister,
        ] {
            assert!(on.contains(op) && !off.contains(op));
        }
    }
}

/// Guard: a display failure must not hold back events already queued.
#[test]
fn an_unreadable_display_does_not_hold_back_a_queued_press() {
    let (client, session) = session();
    client.set_trusted(true);
    register(&session, &[binding("j", ShortcutAction::FocusClockwise)]);
    let (code, mods) = carbon("j");
    assert!(client.press_hotkey(code, mods));
    client.set_displays(Vec::new());
    let tick = session
        .tick()
        .expect("the snapshot failure rides in the tick");
    assert!(
        tick.events.contains(&BackendEvent::ShortcutTriggered(
            ShortcutAction::FocusClockwise
        )),
        "{:?}",
        tick.events
    );
    assert!(tick.snapshot.is_none());
}
