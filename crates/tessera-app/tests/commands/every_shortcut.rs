// SPDX-License-Identifier: GPL-3.0-or-later
//! Every action a chord can carry does something the user can notice: a request reaches a
//! window, a card appears, or the controller restarts. The session, the shortcut route and the
//! configuration are the real ones; only the desktop is a fake.

use tessera_app::wiring::Input;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, ShortcutAction, WindowId};
use tessera_core::WorkspaceId;

const CONFIG: &str = "layouts:\n  - tall\n  - wide\n  - bsp\n";

/// The actions that give no sign today, by the change that will fix them.
const KNOWN: (&str, &[&str]) = (
    "fix-shortcuts-that-change-a-setting-give-no-sign",
    &[
        "toggle-tiling",
        "enable-tiling",
        "disable-tiling",
        "toggle-new-windows-to-main",
        "toggle-presentation-mode",
        "save-focused-window-rule",
    ],
);

/// What has to happen first for the action to have something to do.
fn prelude(id: &str) -> &'static [&'static str] {
    match id {
        "select-tall-layout" => &["select-wide-layout"],
        "decrease-main" => &["increase-main"],
        "swap-main" | "focus-left" | "swap-left" => &["focus-cw"],
        "throw-space-left" | "throw-space-1" => &["throw-space-right"],
        "enable-tiling" => &["disable-tiling"],
        "decrease-window-max-count" => &["increase-window-max-count", "increase-window-max-count"],
        "toggle-scratchpad" => &["assign-scratchpad"],
        "focus-screen-1" | "throw-screen-1" | "swap-screen-1" => &["focus-screen-2"],
        "equalize-splits" => &["expand-main"],
        "flip-bsp-split" => &["cycle-layout-backward"],
        _ => &[],
    }
}

/// Whether the desktop of the test lacks what the action names, so that there is nothing to do.
fn has_no_target(id: &str) -> bool {
    use tessera_core::actions::{IndexedFamily, parse_indexed};
    match parse_indexed(id) {
        Some((IndexedFamily::ThrowSpace, space)) => space > 3,
        Some((_, screen)) => screen > 2,
        // `command1` to `command4` belong to a custom layout, which this build does not run.
        None => id.starts_with("command"),
    }
}

fn press(fx: &mut Fixture, id: &str) -> Vec<String> {
    let action = ShortcutAction::from_key(id).unwrap_or_else(|| panic!("{id} is no shortcut"));
    event(fx, BackendEvent::ShortcutTriggered(action))
}

/// Hands `event` to the session, lets two more ticks settle it, and returns what was shown. The
/// desktop then reports the window that took the focus, as a real one does.
fn event(fx: &mut Fixture, event: BackendEvent) -> Vec<String> {
    fx.shared.events.lock().unwrap().push(event);
    let mut shown = Vec::new();
    for _ in 0..3 {
        let handled = fx.session.handle(Input::Tick);
        handled.result.expect("a shortcut never fails the tick");
        shown.extend(handled.feedback.into_iter().map(|notice| notice.text));
        let focused = fx.shared.log.lock().unwrap().iter().rev().find_map(|line| {
            let id = line.strip_prefix("focus:")?.parse().ok()?;
            Some(WindowId::new(id))
        });
        if let (Some(focused), Some(inventory)) =
            (focused, fx.shared.inventory.lock().unwrap().as_mut())
            && inventory.active_window != Some(focused)
        {
            inventory.active_window = Some(focused);
            let event = BackendEvent::ActiveWindowChanged(Some(focused));
            fx.shared.events.lock().unwrap().push(event);
        }
    }
    shown
}

/// Three windows on one monitor and one on the other, two of the same application, each of
/// them focused once, on a desktop with three workspaces.
fn scene(id: &str) -> Fixture {
    let mut fx = fixture_with(CONFIG, Some(inventory_with_window_four()));
    for (id, class) in [(1, "editor"), (2, "editor"), (3, "mail"), (4, "browser")] {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(id), app_metadata(class, class, class));
    }
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.session.handle(Input::Start).result.unwrap();
    for id in [2, 4, 1] {
        let id = WindowId::new(id);
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .active_window = Some(id);
        event(&mut fx, BackendEvent::ActiveWindowChanged(Some(id)));
    }
    for before in prelude(id) {
        press(&mut fx, before);
    }
    match id {
        // The desktop moved a window and told nobody.
        "reevaluate-windows" => {
            fx.shared
                .inventory
                .lock()
                .unwrap()
                .as_mut()
                .unwrap()
                .windows[1]
                .frame = rect(20, 20, 600, 600);
        }
        // The user went to the second workspace.
        "select-previous-workspace" => {
            let second = WorkspaceId::new(1);
            *fx.shared.active_workspace.lock().unwrap() = second;
            let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
            inventory.workspace = second;
            *fx.shared.inventory.lock().unwrap() = Some(inventory);
            event(&mut fx, BackendEvent::WorkspaceChanged(second));
        }
        _ => {}
    }
    fx.shared.take();
    fx
}

#[test]
fn every_shortcut_gives_a_sign() {
    let silent: Vec<String> = tessera_core::actions::action_ids()
        .into_iter()
        .filter(|id| !has_no_target(id))
        .filter(|id| {
            let mut fx = scene(id);
            let shown = press(&mut fx, id);
            shown.is_empty() && fx.shared.take().is_empty() && !fx.session.relaunch_requested()
        })
        .collect();
    let (change, known) = KNOWN;
    assert_eq!(silent, known, "the actions without a sign, see {change}");
}
