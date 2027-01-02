// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Live Xfwm4 hotkey test: a chord another client grabbed, or a binding that cannot be resolved, is reported per binding.
//!
//! It needs the `all` profile of the live-session harness, which starts the private
//! Xvfb, Xfwm4 and D-Bus session the test drives. Run it only through the script:
//!
//! ```text
//! the all live session cargo test -p tessera-backend-x11 --test smoke_x11 live_hotkey_collision::
//! ```
//!
//! Outside that profile each test prints `UNRUN` and returns without passing,
//! so no run touches the user's session.

use crate::common;

use common::{CTRL_ALT_SHIFT, ctrl_alt_shift, keycode_of, select_xfwm4};
use tessera_backend::OperationResult;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

/// Whether `connection` can take the passive grab of `keycode` with
/// `modifiers` on the root window; an X `Access` error says another client
/// holds it. A grab taken is released at once.
fn can_grab(connection: &RustConnection, root: Window, keycode: u8, modifiers: u16) -> bool {
    use x11rb::protocol::xproto::GrabMode;
    let taken = connection
        .grab_key(
            false,
            root,
            modifiers.into(),
            keycode,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .expect("GrabKey sent")
        .check()
        .is_ok();
    if taken {
        connection
            .ungrab_key(keycode, root, modifiers.into())
            .expect("UngrabKey sent")
            .check()
            .expect("UngrabKey");
    }
    taken
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_chord_another_client_grabbed_is_reported_as_a_collision() {
    // The shortcut inventory is read through xfconf-query, which needs the session bus of `all`.
    if !common::require_profile(
        "a_chord_another_client_grabbed_is_reported_as_a_collision",
        &["all"],
    ) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use tessera_backend::{BindingOwner, ShortcutAction};
    let (holder, screen_num) = common::connect();
    let root = holder.setup().roots[screen_num].root;
    let f9 = keycode_of(&holder, 0xffc6);
    let f10 = keycode_of(&holder, 0xffc7);
    // Another client holds Ctrl+Alt+Shift+F9 before Tessera asks for it.
    holder
        .grab_key(
            false,
            root,
            CTRL_ALT_SHIFT.into(),
            f9,
            x11rb::protocol::xproto::GrabMode::ASYNC,
            x11rb::protocol::xproto::GrabMode::ASYNC,
        )
        .expect("GrabKey sent")
        .check()
        .expect("the holder takes the chord first");

    let session = select_xfwm4();
    let shortcuts = session
        .hotkey_register()
        .expect("global hotkey register operation");
    let taken = ctrl_alt_shift("F9", ShortcutAction::CycleLayoutForward);
    let free = ctrl_alt_shift("F10", ShortcutAction::CycleLayoutBackward);
    let pending = shortcuts
        .register(&[taken.clone(), free])
        .expect("a held chord is a collision, not a failure");
    assert!(
        matches!(pending, OperationResult::PendingConfirmation { .. }),
        "register must not wait for the inventory, got {pending:?}"
    );
    let res = common::await_registered(|| drop(session.tick()), shortcuts);
    let OperationResult::Applied { observed, .. } = res else {
        panic!("expected applied, got {res:?}");
    };
    let collisions = observed.collisions();

    assert_eq!(collisions.len(), 1, "{collisions:?}");
    assert_eq!(collisions[0].binding, taken);
    assert_eq!(collisions[0].owner, BindingOwner::Grabbed);
    // The free chord is Tessera's, and the held one is still the holder's.
    let (other, _) = common::connect();
    assert!(
        !can_grab(&other, root, f10, CTRL_ALT_SHIFT),
        "Tessera holds F10"
    );
    session
        .hotkey_unregister()
        .expect("global hotkey unregister operation")
        .unregister()
        .expect("unregister global shortcuts");
    assert!(
        can_grab(&other, root, f10, CTRL_ALT_SHIFT),
        "F10 is released"
    );
    assert!(
        !can_grab(&other, root, f9, CTRL_ALT_SHIFT),
        "F9 stays the holder's"
    );
}

/// A binding whose key cannot be resolved to a keycode is a diagnostic for
/// that binding alone: the valid bindings in the same set are still
/// installed, and the set is not refused.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_binding_that_cannot_be_resolved_is_reported_per_binding() {
    // The shortcut inventory is read through xfconf-query, which needs the session bus of `all`.
    if !common::require_profile(
        "a_binding_that_cannot_be_resolved_is_reported_per_binding",
        &["all"],
    ) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use tessera_backend::{BindingOwner, ShortcutAction};
    let (other, screen_num) = common::connect();
    let root = other.setup().roots[screen_num].root;
    let valid_keys = [("F9", 0xffc6), ("F10", 0xffc7), ("F11", 0xffc8)];
    let actions = [
        ShortcutAction::CycleLayoutForward,
        ShortcutAction::CycleLayoutBackward,
        ShortcutAction::ReevaluateWindows,
    ];

    let session = select_xfwm4();
    let shortcuts = session
        .hotkey_register()
        .expect("global hotkey register operation");
    let valid: Vec<_> = valid_keys
        .iter()
        .zip(actions)
        .map(|((key, _), action)| ctrl_alt_shift(key, action))
        .collect();
    let unknown = ctrl_alt_shift("NoSuchKey", ShortcutAction::CycleLayoutForward);
    let mut set = valid.clone();
    set.push(unknown.clone());

    let pending = shortcuts
        .register(&set)
        .expect("an unresolvable key is a diagnostic, not a failure");
    assert!(
        matches!(pending, OperationResult::PendingConfirmation { .. }),
        "register must not wait for the inventory, got {pending:?}"
    );
    let res = common::await_registered(|| drop(session.tick()), shortcuts);
    let OperationResult::Applied { observed, .. } = res else {
        panic!("expected applied, got {res:?}");
    };
    let collisions = observed.collisions();

    assert_eq!(collisions.len(), 1, "{collisions:?}");
    assert_eq!(collisions[0].binding, unknown);
    assert!(
        matches!(collisions[0].owner, BindingOwner::Unresolved { .. }),
        "{:?}",
        collisions[0].owner
    );
    for (_, keysym) in valid_keys {
        assert!(
            !can_grab(&other, root, keycode_of(&other, keysym), CTRL_ALT_SHIFT),
            "the valid bindings are reserved"
        );
    }
    session
        .hotkey_unregister()
        .expect("global hotkey unregister operation")
        .unregister()
        .expect("unregister");
    for (_, keysym) in valid_keys {
        assert!(
            can_grab(&other, root, keycode_of(&other, keysym), CTRL_ALT_SHIFT),
            "the reserved bindings are released"
        );
    }
}

/// A physical chord reaches Tessera: real X input (`xdotool key`, the XTEST extension) presses a
/// registered chord and the session reports it as a triggered shortcut. A letter is used: the X
/// server itself consumes Ctrl+Alt+F<n> as a virtual-terminal switch before any grab sees it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_real_key_press_triggers_the_registered_chord() {
    if !common::require_profile(
        "a_real_key_press_triggers_the_registered_chord",
        // The real XFCE session of the VM is profile `x11`; it carries the session bus xfconf needs.
        &["x11", "all"],
    ) {
        return;
    }
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    use std::time::{Duration, Instant};
    use tessera_backend::{BackendEvent, ShortcutAction};
    let session = select_xfwm4();
    let shortcuts = session
        .hotkey_register()
        .expect("global hotkey register operation");
    let chord = ctrl_alt_shift("j", ShortcutAction::CycleLayoutBackward);
    let _ = shortcuts.register(&[chord]).expect("the chord registers");
    let OperationResult::Applied { observed, .. } =
        common::await_registered(|| drop(session.tick()), shortcuts)
    else {
        panic!("the chord is registered");
    };
    println!("registration outcome: {observed:?}");
    let _ = session.events().expect("drain the startup events");

    let (probe, probe_screen) = common::connect();
    let probe_root = probe.setup().roots[probe_screen].root;
    let held = !can_grab(&probe, probe_root, keycode_of(&probe, 0x6a), CTRL_ALT_SHIFT);
    println!("the chord is held by Tessera before the press: {held}");
    let pressed = std::process::Command::new("xdotool")
        .args(["key", "ctrl+alt+shift+j"])
        .status()
        .expect("xdotool runs");
    assert!(pressed.success(), "xdotool key ctrl+alt+shift+j");
    let end = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    let mut tick_errors = Vec::new();
    while Instant::now() < end {
        // The tick drains the X events itself: the chord arrives in its result, not in a later
        // `events()` call, which only holds what the tick left over.
        match session.tick() {
            Ok(tick) => seen.extend(tick.events),
            Err(error) => tick_errors.push(format!("{error:?}")),
        }
        seen.extend(session.events().expect("drain events"));
        if seen.contains(&BackendEvent::ShortcutTriggered(
            ShortcutAction::CycleLayoutBackward,
        )) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    session
        .hotkey_unregister()
        .expect("global hotkey unregister operation")
        .unregister()
        .expect("unregister global shortcuts");
    let modifiers = std::process::Command::new("xmodmap")
        .arg("-pm")
        .output()
        .map_or_else(
            |error| format!("xmodmap: {error}"),
            |out| String::from_utf8_lossy(&out.stdout).into_owned(),
        );
    assert!(
        seen.contains(&BackendEvent::ShortcutTriggered(
            ShortcutAction::CycleLayoutBackward
        )),
        "the physical press never became a shortcut event: {seen:?}\nticks failed: {tick_errors:?}\nmodifier map:\n{modifiers}"
    );
}
