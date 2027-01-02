// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Global shortcuts on a real headless GNOME Shell through the shipped `extension.js`:
//! the `gnome-wayland` live session runs `<this test binary>`. Outside that profile the test reports
//! UNRUN and does nothing.
//!
//! The key is pressed by Mutter's own RemoteDesktop service (`.github/workflows/containers/gnome-session/keypress.py`),
//! so it travels the Shell's real key-binding path; what is checked is that the app receives the
//! action the accelerator was grabbed for, that the Shell's own bindings are reported as
//! collisions instead of being stolen, and that a released accelerator stops triggering.

use std::process::Command;
use std::time::Duration;

use tessera_backend::facets::{
    BindingOwner, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, ShortcutAction,
};
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::{BackendFactory, SessionDriver};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;

#[allow(dead_code, reason = "each test binary uses its own part")]
use crate::support;
use crate::test_env;
use tessera_backend_gnome::doubles::gnome_live;

use gnome_live::{connect, socket};
use support::hotkey_shell::{binding, triggered};

const ALT: u32 = 0xffe9;
const SHIFT: u32 = 0xffe1;
const F7: u32 = 0xffc4;
const F2: u32 = 0xffbf;
const ESCAPE: u32 = 0xff1b;

/// Presses the chord inside the Shell; the helper exits non-zero when RemoteDesktop refuses.
fn press(keysyms: &[u32]) -> Result<(), String> {
    let output = Command::new("python3")
        .args([
            "-c",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../.github/workflows/containers/gnome-session/keypress.py"
            )),
        ])
        .args(keysyms.iter().map(|k| format!("{k:#x}")))
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    }
}

/// Arm before Alt+F2. Even a partially delivered chord can leave the Shell modal.
struct RunDialog;

impl Drop for RunDialog {
    fn drop(&mut self) {
        if std::thread::panicking() {
            gnome_live::ShellState::record("before closing the run dialog");
        }
        if let Err(error) = press(&[ESCAPE]) {
            if std::thread::panicking() {
                eprintln!("could not close the run dialog: {error}");
            } else {
                panic!("could not close the run dialog: {error}");
            }
        }
    }
}

fn triggers_within(driver: &dyn SessionDriver, wait: Duration) -> Vec<ShortcutAction> {
    let events = support::tick::events_until(
        driver,
        "hotkey event",
        wait,
        Duration::from_millis(50),
        |events| !triggered(events).is_empty(),
    );
    triggered(&events)
}

fn triggers_during(driver: &dyn SessionDriver, wait: Duration) -> Vec<ShortcutAction> {
    let deadline = std::time::Instant::now() + wait;
    let mut events = Vec::new();
    while std::time::Instant::now() < deadline {
        events.extend(driver.events().unwrap());
        support::tick::wait_for_work(driver, Duration::from_millis(50));
    }
    events.extend(driver.events().unwrap());
    triggered(&events)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_grabbed_accelerator_reaches_the_app_and_a_shell_binding_is_a_named_collision() {
    if !test_env::require_profile("wayland_hotkeys_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let _shell = gnome_live::ShellState::observe();
    let (client, _epoch) = connect(&socket());
    let adapter = GnomeWaylandAdapter::with_client(client);
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();
    let register = driver
        .hotkey_register()
        .expect("the shipped extension announces global hotkeys");

    // Alt+F2 is the Shell's run dialog: it is the Shell's, so it must come back as a collision.
    let outcome = match register
        .register(&[
            binding("F7", true, ShortcutAction::CycleLayoutForward),
            binding("F2", false, ShortcutAction::FocusMain),
        ])
        .unwrap()
    {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("registration not applied: {other:?}"),
    };
    let HotkeyRegisterOutcome::Executed { collisions } = outcome else {
        panic!("not executed: {outcome:?}");
    };
    let collided: Vec<(ShortcutAction, BindingOwner)> = collisions
        .iter()
        .map(|c| (c.binding.action, c.owner.clone()))
        .collect();
    assert_eq!(collided.len(), 1, "{collided:?}");
    assert_eq!(collided[0].0, ShortcutAction::FocusMain, "{collided:?}");
    assert!(
        matches!(collided[0].1, BindingOwner::Occupied { .. }),
        "the run dialog binding must be named as occupied: {collided:?}"
    );

    // Control: nothing is pending before the press.
    assert_eq!(triggered(&driver.events().unwrap()), Vec::new());

    press(&[ALT, SHIFT, F7]).expect("press Alt+Shift+F7");
    assert_eq!(
        triggers_within(&*driver, Duration::from_secs(10)),
        vec![ShortcutAction::CycleLayoutForward],
        "Alt+Shift+F7 pressed in the Shell must reach the app"
    );

    // The refused accelerator still belongs to the Shell: pressing it triggers nothing of ours.
    {
        let _dialog = RunDialog;
        press(&[ALT, F2]).expect("press Alt+F2");
        assert_eq!(
            triggers_during(&*driver, Duration::from_secs(2)),
            Vec::new()
        );
    }

    // The released shortcut must not reach the app.
    let release = driver.hotkey_unregister().unwrap();
    match release.unregister().unwrap() {
        OperationResult::Applied { observed, .. } => {
            assert_eq!(observed, HotkeyUnregisterOutcome::Executed)
        }
        other => panic!("release not applied: {other:?}"),
    }
    press(&[ALT, SHIFT, F7]).expect("press Alt+Shift+F7");
    assert_eq!(
        triggers_during(&*driver, Duration::from_secs(2)),
        Vec::new()
    );
}
