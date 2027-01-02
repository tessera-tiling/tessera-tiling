// SPDX-License-Identifier: GPL-3.0-or-later
//! Global shortcuts: what the script announces, what it is asked to grab, what it answers.

use crate::fake_script::{Daemon, QUICK, Script, answer, serve_on_bus};
use crate::{admitting_adapter, resync};
use std::sync::Arc;
use tessera_backend::facets::{
    BindingOwner, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, KeyChord, Modifiers,
    ShortcutAction,
};
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::{BackendEvent, BackendFactory, SessionDriver};
use tessera_backend_kwin::KWinWaylandAdapter;
use tessera_backend_kwin::protocol::{
    KWinCommand, KWinEvent, KWinPush, KWinReply, KWinResponse, WireHotkey,
};

fn binding(key: &str, action: ShortcutAction) -> KeyBinding {
    KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers {
                control: true,
                alt: true,
                ..Modifiers::NONE
            },
        },
        action,
    }
}

/// A driver over a connected script that announced the shortcut commands, and that script.
fn driver_with_script() -> Option<(Daemon, Script, u64, Box<dyn SessionDriver>)> {
    let daemon = Daemon::start(QUICK)?;
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&daemon.client));
    let driver = adapter.open_inspection().expect("the session");
    Some((daemon, script, epoch, driver))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_announced_hotkey_command_makes_the_driver_serve_both_hotkey_facets() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.hello_announcing(&[
        "request_snapshot_page",
        "register_hotkeys",
        "unregister_hotkeys",
    ]);
    let driver = adapter.open_inspection().expect("the session");
    assert!(driver.hotkey_register().is_some(), "register facet");
    assert!(driver.hotkey_unregister().is_some(), "unregister facet");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_script_without_the_hotkey_commands_leaves_the_facets_out() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    script.hello_announcing(&["request_snapshot_page"]);
    let driver = adapter.open_inspection().expect("the session");
    assert!(driver.hotkey_register().is_none());
    assert!(driver.hotkey_unregister().is_none());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn registering_sends_one_sequence_per_chord_and_refuses_a_repeat_before_sending() {
    let Some((_daemon, script, epoch, driver)) = driver_with_script() else {
        return;
    };
    let thread = answer(&script, epoch, 1, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        other => panic!("unexpected {other:?}"),
    });
    let bindings = [
        binding("k", ShortcutAction::ToggleFloat),
        binding("K", ShortcutAction::ToggleSticky),
        binding("left", ShortcutAction::FocusMain),
    ];
    let result = driver
        .hotkey_register()
        .expect("register facet")
        .register(&bindings)
        .expect("the script answers");
    let OperationResult::Applied {
        observed: HotkeyRegisterOutcome::Executed { collisions },
        ..
    } = result
    else {
        panic!("expected Applied, got {result:?}");
    };
    assert_eq!(collisions.len(), 1);
    assert_eq!(collisions[0].binding, bindings[1]);
    assert_eq!(collisions[0].owner, BindingOwner::Duplicate);

    let sent = thread.join().expect("the script thread ends");
    let [KWinCommand::RegisterHotkeys { hotkeys, .. }] = sent.as_slice() else {
        panic!("expected one RegisterHotkeys, got {sent:?}");
    };
    let sequences: Vec<_> = hotkeys
        .iter()
        .map(|hotkey| hotkey.sequence.as_str())
        .collect();
    assert_eq!(sequences, ["Ctrl+Alt+K", "Ctrl+Alt+Left"]);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_pressed_shortcut_triggers_the_action_it_was_grabbed_for() {
    let Some((_daemon, script, epoch, driver)) = driver_with_script() else {
        return;
    };
    let thread = answer(&script, epoch, 1, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        other => panic!("unexpected {other:?}"),
    });
    let bindings = [
        binding("k", ShortcutAction::ToggleFloat),
        binding("j", ShortcutAction::FocusMain),
    ];
    driver
        .hotkey_register()
        .expect("register facet")
        .register(&bindings)
        .expect("the script answers");
    let sent = thread.join().expect("the script thread ends");
    let [KWinCommand::RegisterHotkeys { hotkeys, .. }] = sent.as_slice() else {
        panic!("expected one RegisterHotkeys, got {sent:?}");
    };
    let WireHotkey { id: second, .. } = hotkeys[1].clone();

    let pushed = script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
        seq: 1,
        epoch,
        hotkey_id: second,
    }));
    assert_eq!(pushed, KWinReply::Accepted);
    // An id nobody grabbed triggers nothing.
    let stray = script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
        seq: 2,
        epoch,
        hotkey_id: 99,
    }));
    assert_eq!(stray, KWinReply::Accepted);
    let events = driver.events().expect("events");
    assert!(
        events.contains(&BackendEvent::ShortcutTriggered(ShortcutAction::FocusMain)),
        "{events:?}"
    );
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, BackendEvent::ShortcutTriggered(_)))
            .count(),
        1,
        "{events:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_lost_registration_reply_drops_the_session_and_allows_reregistration() {
    let Some((daemon, script, epoch, driver)) = driver_with_script() else {
        return;
    };
    let binding = binding("k", ShortcutAction::ToggleFloat);
    let first = answer(&script, epoch, 1, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        other => panic!("unexpected {other:?}"),
    });
    driver
        .hotkey_register()
        .unwrap()
        .register(std::slice::from_ref(&binding))
        .unwrap();
    let first_commands = first.join().unwrap();
    let KWinCommand::RegisterHotkeys { hotkeys, .. } = &first_commands[0] else {
        panic!("expected registration")
    };
    let previous_id = hotkeys[0].id;
    let polling = script.clone();
    let lost = std::thread::spawn(move || {
        loop {
            match polling.poll(epoch) {
                KWinReply::Command(KWinCommand::RegisterHotkeys { hotkeys, .. }) => break hotkeys,
                KWinReply::Idle => {}
                other => panic!("unexpected {other:?}"),
            }
        }
    });
    let result = driver
        .hotkey_register()
        .unwrap()
        .register(std::slice::from_ref(&binding))
        .unwrap();
    assert!(matches!(
        result,
        OperationResult::Partial {
            detail: tessera_backend::DiagnosticCode::ConfirmationTimeout,
            ..
        }
    ));
    assert!(!lost.join().unwrap().is_empty());
    let old_id = previous_id;
    // The first timeout is the only unanswered request.
    assert!(!daemon.client.is_connected());
    assert!(matches!(
        script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
            seq: 1,
            epoch,
            hotkey_id: old_id,
        })),
        KWinReply::Refused { .. }
    ));
    driver
        .tick()
        .expect("disconnected tick suspends the session");
    let next_epoch = script.open();
    resync(&daemon.client, &script, next_epoch);
    assert_eq!(
        script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
            seq: 1,
            epoch: next_epoch,
            hotkey_id: old_id,
        })),
        KWinReply::Accepted
    );
    assert!(
        !driver
            .events()
            .unwrap()
            .contains(&BackendEvent::ShortcutTriggered(
                ShortcutAction::ToggleFloat
            ))
    );
    let answer_thread = answer(&script, next_epoch, 1, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        other => panic!("unexpected {other:?}"),
    });
    assert!(matches!(
        driver
            .hotkey_register()
            .unwrap()
            .register(&[binding])
            .unwrap(),
        OperationResult::Applied { .. }
    ));
    let commands = answer_thread.join().unwrap();
    let KWinCommand::RegisterHotkeys { hotkeys, .. } = &commands[0] else {
        panic!("expected registration")
    };
    assert_eq!(
        script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
            seq: 2,
            epoch: next_epoch,
            hotkey_id: hotkeys[0].id,
        })),
        KWinReply::Accepted
    );
    assert!(
        driver
            .events()
            .unwrap()
            .contains(&BackendEvent::ShortcutTriggered(
                ShortcutAction::ToggleFloat
            ))
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_unsupported_release_forgets_shortcut_routes() {
    let Some((_daemon, script, epoch, driver)) = driver_with_script() else {
        return;
    };
    let thread = answer(&script, epoch, 2, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        KWinCommand::UnregisterHotkeys { operation_id, .. } => crate::outcome(
            tessera_backend_kwin::protocol::OperationReply::Unsupported {
                operation_id: *operation_id,
                reason: "no such operation".to_owned(),
            },
        ),
        other => panic!("unexpected {other:?}"),
    });
    driver
        .hotkey_register()
        .unwrap()
        .register(&[binding("k", ShortcutAction::ToggleFloat)])
        .unwrap();
    assert!(matches!(
        driver.hotkey_unregister().unwrap().unregister().unwrap(),
        OperationResult::Unsupported { .. }
    ));
    let sent = thread.join().expect("script answered");
    let KWinCommand::RegisterHotkeys { hotkeys, .. } = &sent[0] else {
        panic!("expected registration")
    };
    assert_eq!(
        script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
            seq: 1,
            epoch,
            hotkey_id: hotkeys[0].id,
        })),
        KWinReply::Accepted
    );
    let events = driver.events().expect("events");
    assert!(
        !events.contains(&BackendEvent::ShortcutTriggered(
            ShortcutAction::ToggleFloat
        )),
        "{events:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unregistering_releases_the_grabs_and_a_later_press_triggers_nothing() {
    let Some((_daemon, script, epoch, driver)) = driver_with_script() else {
        return;
    };
    let thread = answer(&script, epoch, 2, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        KWinCommand::UnregisterHotkeys { operation_id, .. } => KWinResponse::HotkeysReleased {
            operation_id: *operation_id,
            released: 1,
        },
        other => panic!("unexpected {other:?}"),
    });
    let bindings = [binding("k", ShortcutAction::ToggleFloat)];
    driver
        .hotkey_register()
        .expect("register facet")
        .register(&bindings)
        .expect("registered");
    let released = driver
        .hotkey_unregister()
        .expect("unregister facet")
        .unregister()
        .expect("released");
    assert!(matches!(
        released,
        OperationResult::Applied {
            observed: HotkeyUnregisterOutcome::Executed,
            ..
        }
    ));
    let sent = thread.join().expect("the script thread ends");
    let KWinCommand::RegisterHotkeys { hotkeys, .. } = &sent[0] else {
        panic!("expected RegisterHotkeys first, got {sent:?}");
    };
    script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
        seq: 1,
        epoch,
        hotkey_id: hotkeys[0].id,
    }));
    let events = driver.events().expect("events");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, BackendEvent::ShortcutTriggered(_))),
        "{events:?}"
    );
}

/// KWin's shortcut component as `wake_script` sees it. The test delivers the event itself.
struct Shortcuts;

#[zbus::interface(name = "org.kde.kglobalaccel.Component")]
impl Shortcuts {
    #[zbus(name = "shortcutNames")]
    fn shortcut_names(&self) -> Vec<String> {
        vec!["tessera:Ctrl+Alt+I".to_owned()]
    }

    #[zbus(name = "invokeShortcut")]
    fn invoke_shortcut(&self, _name: &str) {}
}

/// Tessera triggered the shortcut before the script had a session, and KWin delivers it only after
/// Tessera has registered the same shortcut: it does nothing. The next press is the user's.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_shortcut_that_woke_the_script_does_nothing_when_it_arrives_late() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let component = futures_lite::future::block_on(async {
        zbus::connection::Builder::session()
            .name("org.kde.kglobalaccel")
            .serve_at("/component/kwin", Shortcuts)
            .build()
            .await
    })
    .expect("the shortcut component");
    let shown = binding("i", ShortcutAction::DisplayCurrentLayout);
    assert!(
        daemon
            .client
            .wake_script(&component, &shown.chord)
            .expect("KWin answers")
    );

    let epoch = script.open();
    resync(&daemon.client, &script, epoch);
    assert!(
        !daemon
            .client
            .wake_script(&component, &shown.chord)
            .expect("KWin answers"),
        "a script with a session is left alone"
    );
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&daemon.client));
    let driver = adapter.open_inspection().expect("the session");
    let thread = answer(&script, epoch, 1, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        other => panic!("unexpected {other:?}"),
    });
    driver
        .hotkey_register()
        .expect("register facet")
        .register(&[shown])
        .expect("the script answers");
    let sent = thread.join().expect("the script thread ends");
    let [KWinCommand::RegisterHotkeys { hotkeys, .. }] = sent.as_slice() else {
        panic!("expected one RegisterHotkeys, got {sent:?}");
    };

    for (seq, expected) in [(1, 0), (2, 1)] {
        let reply = script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
            seq,
            epoch,
            hotkey_id: hotkeys[0].id,
        }));
        assert_eq!(reply, KWinReply::Accepted);
        let acted = driver
            .events()
            .expect("events")
            .iter()
            .filter(|event| matches!(event, BackendEvent::ShortcutTriggered(_)))
            .count();
        assert_eq!(acted, expected, "event {seq}");
    }
}

/// The script still has the numbers of a Tessera that crashed. Such an event arrives before this
/// Tessera has registered its shortcuts and is read after it: no shortcut acts.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_event_with_the_number_of_an_earlier_process_does_nothing() {
    let Some((_daemon, script, epoch, driver)) = driver_with_script() else {
        return;
    };
    // The first number of each process, before the numbers started at a place of their own.
    let reply = script.push(&KWinPush::Event(KWinEvent::HotkeyTriggered {
        seq: 1,
        epoch,
        hotkey_id: 0x1_0000,
    }));
    assert_eq!(reply, KWinReply::Accepted);
    let thread = answer(&script, epoch, 1, |command| match command {
        KWinCommand::RegisterHotkeys {
            operation_id,
            hotkeys,
            ..
        } => KWinResponse::HotkeysRegistered {
            operation_id: *operation_id,
            registered: hotkeys.iter().map(|hotkey| hotkey.id).collect(),
        },
        other => panic!("unexpected {other:?}"),
    });
    driver
        .hotkey_register()
        .expect("register facet")
        .register(&[binding("k", ShortcutAction::ToggleFloat)])
        .expect("the script answers");
    thread.join().expect("the script thread ends");

    let events = driver.events().expect("events");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, BackendEvent::ShortcutTriggered(_))),
        "{events:?}"
    );
}
