// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Global shortcuts through the GNOME extension, against a fake extension on a real unix socket:
//! the facet exists only when the extension announces it, a registration is applied only when the
//! extension accounted for every accelerator, refusals come back as named collisions (never as
//! success), a pressed accelerator reaches the app as the action it was grabbed for, release lets
//! go, and a restarted Shell is given the grabs again.

use crate::support;

use std::time::Duration;

use support::MockPeerVerifier;
use support::hotkey_shell::{HotkeyShell, binding, triggered};
use support::tick::{tick_until, wait_for_pushed_event};
use tessera_backend::facets::{
    BindingOwner, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, ShortcutAction,
};
use tessera_backend::operation::{DiagnosticCode, OperationResult};
use tessera_backend::registry::{BackendEvent, BackendFactory, SessionDriver};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector, Redialer};
use tessera_backend_gnome::doubles::fake_shell::Dir;

const UID: u32 = 1000;
const VERIFIER: MockPeerVerifier = MockPeerVerifier { reported_uid: UID };
const SETTLE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);

/// The id the daemon gave the binding at `position` in the `registration`-th `register_hotkeys`.
fn id_at(shell: &HotkeyShell, registration: usize, position: u32) -> u32 {
    let script = shell.script.lock().unwrap();
    script.registrations[registration]
        .iter()
        .map(|h| h.id)
        .find(|id| id & 0xffff == position)
        .expect("that binding was sent")
}

/// An adapter connected to `shell`, with a driver opened on it.
fn session(dir: &Dir, redial: bool) -> (GnomeWaylandAdapter, Box<dyn SessionDriver>) {
    let mut adapter = GnomeWaylandAdapter::new();
    if redial {
        adapter = adapter.with_redial(Redialer::new(
            GnomeConnector::new(dir.socket(), UID),
            VERIFIER,
        ));
    }
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        let state = GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
        assert!(
            matches!(state, ConnectorState::Connected { .. }),
            "{state:?}"
        );
    }
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();
    (adapter, driver)
}

fn applied<T: std::fmt::Debug>(result: OperationResult<T>) -> T {
    match result {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("not applied: {other:?}"),
    }
}

/// Events the driver reports, waited for until `done` holds.
fn events_until(
    driver: &dyn SessionDriver,
    what: &str,
    done: impl Fn(&[BackendEvent]) -> bool,
) -> Vec<BackendEvent> {
    support::tick::events_until(driver, what, SETTLE, POLL, done)
}

/// Ticks `driver` until it dialed the restarted Shell. The tick that reconnects grabs what is
/// wanted again, answer included, before it reads the snapshot: once this returns, the Shell
/// has seen the restoration.
fn resumed(driver: &dyn SessionDriver, what: &str) {
    tick_until(driver, what, SETTLE, POLL, |tick| tick.snapshot.is_some());
}

/// The accelerator `id` is pressed in the Shell, and this returns once the push is queued on
/// `driver` and still unread. What was queued before is drained first, so only this push can
/// wake the descriptor.
fn press_until_queued(driver: &dyn SessionDriver, shell: &HotkeyShell, id: u32) {
    driver.events().unwrap();
    shell.press(id);
    wait_for_pushed_event(driver, "the pressed accelerator", SETTLE);
}

#[test]
fn an_extension_that_does_not_announce_hotkeys_has_no_hotkey_facet() {
    let dir = Dir::new("hotkeys-old");
    let shell = HotkeyShell::start(&dir, false);
    let (adapter, driver) = session(&dir, false);
    assert!(driver.hotkey_register().is_none());
    assert!(driver.hotkey_unregister().is_none());
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn a_registration_is_applied_with_every_refusal_named_and_each_grab_triggers_its_action() {
    let dir = Dir::new("hotkeys-register");
    let shell = HotkeyShell::start(&dir, true);
    {
        let mut script = shell.script.lock().unwrap();
        script.occupied.insert(
            "<Alt><Shift>Left".to_owned(),
            "org.gnome.desktop.wm.keybindings switch-input-source".to_owned(),
        );
        script.grabbed_elsewhere.insert("<Alt>k".to_owned());
    }
    let (adapter, driver) = session(&dir, false);
    let facet = driver.hotkey_register().expect("announced");
    let bindings = [
        binding("space", true, ShortcutAction::CycleLayoutForward),
        binding("left", true, ShortcutAction::FocusClockwise),
        binding("k", false, ShortcutAction::FocusMain),
        binding("nonsense-key", false, ShortcutAction::ToggleFloat),
        binding("j", false, ShortcutAction::SwapMain),
    ];
    let outcome = applied(facet.register(&bindings).unwrap());
    let HotkeyRegisterOutcome::Executed { collisions } = outcome else {
        panic!("not executed: {outcome:?}");
    };
    let collided: Vec<(ShortcutAction, BindingOwner)> = collisions
        .into_iter()
        .map(|c| (c.binding.action, c.owner))
        .collect();
    assert_eq!(
        collided,
        vec![
            (
                ShortcutAction::FocusClockwise,
                BindingOwner::occupied_command(
                    "org.gnome.desktop.wm.keybindings switch-input-source"
                )
            ),
            (ShortcutAction::FocusMain, BindingOwner::Grabbed),
            (
                ShortcutAction::ToggleFloat,
                BindingOwner::Unresolved {
                    reason: tessera_backend::facets::UnresolvedReason::KeysymUnmapped
                }
            ),
        ]
    );
    {
        let script = shell.script.lock().unwrap();
        let sent: Vec<(u32, &str)> = script.registrations[0]
            .iter()
            .map(|h| (h.id, h.accelerator.as_str()))
            .collect();
        let sent: Vec<(u32, &str)> = sent.into_iter().map(|(id, a)| (id & 0xffff, a)).collect();
        assert_eq!(
            sent,
            vec![
                (0, "<Alt><Shift>space"),
                (1, "<Alt><Shift>Left"),
                (2, "<Alt>k"),
                (4, "<Alt>j")
            ],
            "the unresolvable key never leaves the daemon"
        );
    }

    // The cycle-layout accelerator is pressed: the app receives that action. The refused one
    // is pressed too (a Shell binding fired, not Tessera's): nothing is reported for it.
    shell.press(id_at(&shell, 0, 1));
    shell.press(id_at(&shell, 0, 0));
    shell.press(id_at(&shell, 0, 4));
    let seen = events_until(&*driver, "the pressed accelerators", |events| {
        triggered(events).len() >= 2
    });
    assert_eq!(
        triggered(&seen),
        vec![ShortcutAction::CycleLayoutForward, ShortcutAction::SwapMain]
    );
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn an_answer_that_leaves_an_accelerator_unaccounted_for_is_not_applied() {
    let dir = Dir::new("hotkeys-partial");
    let shell = HotkeyShell::start(&dir, true);
    shell.script.lock().unwrap().forget_position = Some(1);
    let (adapter, driver) = session(&dir, false);
    let facet = driver.hotkey_register().unwrap();
    let result = facet
        .register(&[
            binding("space", true, ShortcutAction::CycleLayoutForward),
            binding("j", false, ShortcutAction::FocusMain),
        ])
        .unwrap();
    assert!(
        matches!(
            result,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation
            }
        ),
        "{result:?}"
    );
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn releasing_lets_go_of_the_grabs_and_a_second_release_changes_nothing() {
    let dir = Dir::new("hotkeys-release");
    let shell = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, false);
    driver
        .hotkey_register()
        .unwrap()
        .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
        .unwrap();
    let release = driver.hotkey_unregister().unwrap();
    assert_eq!(
        applied(release.unregister().unwrap()),
        HotkeyUnregisterOutcome::Executed
    );
    assert_eq!(
        applied(release.unregister().unwrap()),
        HotkeyUnregisterOutcome::NoOp
    );
    // A press that was in flight when the grab was released triggers nothing.
    press_until_queued(&*driver, &shell, id_at(&shell, 0, 0));
    assert_eq!(triggered(&driver.events().unwrap()), Vec::new());
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn a_restarted_shell_is_given_the_grabs_again() {
    let dir = Dir::new("hotkeys-restart");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let bindings = [binding("space", true, ShortcutAction::CycleLayoutForward)];
    applied(
        driver
            .hotkey_register()
            .unwrap()
            .register(&bindings)
            .unwrap(),
    );
    first.crash();

    let second = HotkeyShell::start(&dir, true);
    resumed(&*driver, "the grabs to be asked again");
    {
        let script = second.script.lock().unwrap();
        assert_eq!(script.registrations[0][0].accelerator, "<Alt><Shift>space");
    }
    second.press(id_at(&second, 0, 0));
    let seen = events_until(&*driver, "the press on the new connection", |events| {
        !triggered(events).is_empty()
    });
    assert_eq!(triggered(&seen), vec![ShortcutAction::CycleLayoutForward]);
    drop(driver);
    drop(adapter);
    second.crash();
}

#[test]
fn a_press_queued_before_a_new_registration_keeps_the_action_it_was_grabbed_for() {
    let dir = Dir::new("hotkeys-regrab");
    let shell = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, false);
    let facet = driver.hotkey_register().unwrap();
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
            .unwrap(),
    );
    // The press of the first grab is on the wire while the same position is given another action.
    press_until_queued(&*driver, &shell, id_at(&shell, 0, 0));
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::FocusMain)])
            .unwrap(),
    );
    assert_ne!(
        id_at(&shell, 0, 0),
        id_at(&shell, 1, 0),
        "an id names one grab"
    );
    shell.press(id_at(&shell, 1, 0));
    let seen = events_until(&*driver, "both presses", |events| {
        triggered(events).len() >= 2
    });
    assert_eq!(
        triggered(&seen),
        vec![
            ShortcutAction::CycleLayoutForward,
            ShortcutAction::FocusMain
        ]
    );
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn a_registration_lost_with_the_connection_is_grabbed_again_when_the_shell_is_back() {
    let dir = Dir::new("hotkeys-lost");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let facet = driver.hotkey_register().unwrap();
    first.crash();
    let bindings = [binding("space", true, ShortcutAction::CycleLayoutForward)];
    assert!(facet.register(&bindings).is_err(), "nobody answered it");

    let second = HotkeyShell::start(&dir, true);
    resumed(&*driver, "the wanted grabs to be asked");
    second.press(id_at(&second, 0, 0));
    let seen = events_until(&*driver, "the press on the new connection", |events| {
        !triggered(events).is_empty()
    });
    assert_eq!(triggered(&seen), vec![ShortcutAction::CycleLayoutForward]);
    drop(driver);
    drop(adapter);
    second.crash();
}

#[test]
fn what_the_returned_shell_refused_is_reported_through_the_poll_of_the_app() {
    let dir = Dir::new("hotkeys-recollide");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let facet = driver.hotkey_register().unwrap();
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
            .unwrap(),
    );
    assert!(
        facet.poll_reregister_keymap().unwrap().is_none(),
        "nothing was restored yet"
    );
    first.crash();

    let second = HotkeyShell::start(&dir, true);
    second.script.lock().unwrap().occupied.insert(
        "<Alt><Shift>space".to_owned(),
        "org.gnome.shell.keybindings toggle-overview".to_owned(),
    );
    resumed(&*driver, "the restored registration to be reported");
    let polled = facet
        .poll_reregister_keymap()
        .unwrap()
        .expect("the restored registration was never reported");
    let HotkeyRegisterOutcome::Executed { collisions } = applied(polled) else {
        panic!("not executed");
    };
    assert_eq!(collisions.len(), 1);
    assert_eq!(
        collisions[0].binding.action,
        ShortcutAction::CycleLayoutForward
    );
    assert_eq!(
        collisions[0].owner,
        BindingOwner::occupied_command("org.gnome.shell.keybindings toggle-overview")
    );
    assert!(
        facet.poll_reregister_keymap().unwrap().is_none(),
        "it is reported once"
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

fn released_shell_session(
    name: &str,
) -> (
    Dir,
    HotkeyShell,
    GnomeWaylandAdapter,
    Box<dyn SessionDriver>,
) {
    let dir = Dir::new(name);
    let shell = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, false);
    (dir, shell, adapter, driver)
}

#[test]
fn without_a_connection_a_register_and_a_release_are_unsupported_not_applied() {
    let (_dir, shell, adapter, driver) = released_shell_session("hotkeys-offline");
    let bindings = [binding("space", true, ShortcutAction::CycleLayoutForward)];
    shell.crash();
    // The first call finds the peer gone and fails; the connection is down after it.
    assert!(
        driver
            .hotkey_register()
            .unwrap()
            .register(&bindings)
            .is_err()
    );
    let registered = driver
        .hotkey_register()
        .unwrap()
        .register(&bindings)
        .unwrap();
    assert!(
        matches!(
            registered,
            OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable
            }
        ),
        "{registered:?}"
    );
    let released = driver.hotkey_unregister().unwrap().unregister().unwrap();
    assert!(
        matches!(
            released,
            OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable
            }
        ),
        "{released:?}"
    );
    drop(driver);
    drop(adapter);
}

#[test]
fn a_refused_release_keeps_the_grabs_routed_and_asked_for_again() {
    let dir = Dir::new("hotkeys-denied");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let facet = driver.hotkey_register().unwrap();
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
            .unwrap(),
    );
    first.script.lock().unwrap().refuse = Some("no such thing".to_owned());
    let denied = facet
        .register(&[binding("j", false, ShortcutAction::FocusMain)])
        .unwrap();
    assert!(
        matches!(
            denied,
            OperationResult::Denied {
                reason: DiagnosticCode::RequestFailed
            }
        ),
        "{denied:?}"
    );
    let release = driver.hotkey_unregister().unwrap().unregister().unwrap();
    assert!(
        matches!(release, OperationResult::Denied { .. }),
        "{release:?}"
    );
    // The extension may still hold the grab: it keeps triggering its action.
    first.script.lock().unwrap().refuse = None;
    first.press(id_at(&first, 0, 0));
    let seen = events_until(
        &*driver,
        "the press of a grab whose release was refused",
        |e| !triggered(e).is_empty(),
    );
    assert_eq!(triggered(&seen), vec![ShortcutAction::CycleLayoutForward]);
    first.crash();

    // The release never happened, so the grabs come back on the next connection.
    let second = HotkeyShell::start(&dir, true);
    resumed(&*driver, "the grabs to be asked again");
    assert_eq!(
        second.script.lock().unwrap().registrations[0][0].accelerator,
        "<Alt><Shift>space"
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

#[test]
fn a_refused_registration_leaves_the_earlier_one_to_come_back() {
    let dir = Dir::new("hotkeys-denied-keeps");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let facet = driver.hotkey_register().unwrap();
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
            .unwrap(),
    );
    first.script.lock().unwrap().refuse = Some("no such thing".to_owned());
    assert!(matches!(
        facet
            .register(&[binding("j", false, ShortcutAction::FocusMain)])
            .unwrap(),
        OperationResult::Denied { .. }
    ));
    first.crash();

    let second = HotkeyShell::start(&dir, true);
    resumed(&*driver, "the grabs to be asked again");
    assert_eq!(
        second.script.lock().unwrap().registrations[0][0].accelerator,
        "<Alt><Shift>space"
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

#[test]
fn a_command_nobody_answers_is_a_confirmation_timeout() {
    let (_dir, shell, adapter, driver) = released_shell_session("hotkeys-silent");
    shell.script.lock().unwrap().silent = true;
    let registered = driver
        .hotkey_register()
        .unwrap()
        .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
        .unwrap();
    assert!(
        matches!(
            registered,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::ConfirmationTimeout
            }
        ),
        "{registered:?}"
    );
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn a_release_nobody_answers_is_a_confirmation_timeout() {
    let (_dir, shell, adapter, driver) = released_shell_session("hotkeys-silent-release");
    shell.script.lock().unwrap().silent = true;
    let released = driver.hotkey_unregister().unwrap().unregister().unwrap();
    assert!(
        matches!(
            released,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::ConfirmationTimeout
            }
        ),
        "{released:?}"
    );
    drop(driver);
    drop(adapter);
    shell.crash();
}

#[test]
fn an_unanswered_release_keeps_the_grabs_wanted_until_a_release_is_confirmed() {
    let dir = Dir::new("hotkeys-silent-keeps");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let facet = driver.hotkey_register().unwrap();
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
            .unwrap(),
    );
    first.script.lock().unwrap().silent = true;
    let unanswered = driver.hotkey_unregister().unwrap().unregister().unwrap();
    assert!(
        matches!(
            unanswered,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::ConfirmationTimeout
            }
        ),
        "{unanswered:?}"
    );
    first.crash();

    // No confirmed release: the grabs the extension may have held are asked for again.
    let second = HotkeyShell::start(&dir, true);
    resumed(
        &*driver,
        "the grabs to be asked again after an unanswered release",
    );
    assert_eq!(
        second.script.lock().unwrap().registrations[0][0].accelerator,
        "<Alt><Shift>space"
    );
    // Only a confirmed release lets go of them.
    assert_eq!(
        applied(driver.hotkey_unregister().unwrap().unregister().unwrap()),
        HotkeyUnregisterOutcome::Executed
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

#[test]
fn a_released_registration_is_not_grabbed_again_when_the_shell_comes_back() {
    let dir = Dir::new("hotkeys-released-restart");
    let first = HotkeyShell::start(&dir, true);
    let (adapter, driver) = session(&dir, true);
    let facet = driver.hotkey_register().unwrap();
    applied(
        facet
            .register(&[binding("space", true, ShortcutAction::CycleLayoutForward)])
            .unwrap(),
    );
    applied(driver.hotkey_unregister().unwrap().unregister().unwrap());
    first.crash();

    let second = HotkeyShell::start(&dir, true);
    // The tick that redials grabs what is wanted before it reads the snapshot, so once it
    // returns the Shell has seen every command it will ever get from this connection.
    resumed(&*driver, "the driver to redial the returned Shell");
    assert!(second.script.lock().unwrap().registrations.is_empty());
    assert!(facet.poll_reregister_keymap().unwrap().is_none());
    drop(driver);
    drop(adapter);
    second.crash();
}

#[test]
fn an_unread_restoration_does_not_outlive_the_next_register_or_release() {
    for release in [false, true] {
        let dir = Dir::new(if release {
            "hotkeys-stale-rel"
        } else {
            "hotkeys-stale-reg"
        });
        let first = HotkeyShell::start(&dir, true);
        let (adapter, driver) = session(&dir, true);
        let facet = driver.hotkey_register().unwrap();
        let bindings = [binding("space", true, ShortcutAction::CycleLayoutForward)];
        applied(facet.register(&bindings).unwrap());
        first.crash();
        let second = HotkeyShell::start(&dir, true);
        resumed(&*driver, "the grabs to be asked again");
        // The restoration is never polled; the app registers or releases on its own instead.
        if release {
            applied(driver.hotkey_unregister().unwrap().unregister().unwrap());
        } else {
            applied(facet.register(&bindings).unwrap());
        }
        assert!(
            facet.poll_reregister_keymap().unwrap().is_none(),
            "the answer of the old restoration is stale (release: {release})"
        );
        drop(driver);
        drop(adapter);
        second.crash();
    }
}
