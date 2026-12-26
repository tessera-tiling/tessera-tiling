// SPDX-License-Identifier: GPL-3.0-or-later
//! What changes while the laptop is away from its desk: the workspaces, and the desk itself.
use super::*;
use tessera_core::WorkspaceId;
use tessera_core::observed::WindowMembership;

fn membership(f: &Fixture, id: u64) -> WindowMembership {
    let s = f.session.state();
    s.effective_membership(s.window(WindowId::new(id)).unwrap())
}

/// Docks with window 3 on the second of three workspaces. `removed`: while undocked the first one
/// went, so the numbers moved down. `keys`: the desktop names its workspaces.
fn dock(removed: bool, keys: bool) -> (WindowMembership, Vec<String>) {
    let list = |s: &mut Snapshot, names: &[&str]| {
        s.workspaces = (0..names.len() as u32).map(WorkspaceId::new).collect();
        if keys {
            s.workspace_keys = names.iter().map(ToString::to_string).collect();
        }
    };
    let mut first = snapshot();
    list(&mut first, &["a", "b", "c"]);
    first.windows[2].membership = WorkspaceId::new(1).into();
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    if removed {
        change(&mut f, |s| {
            s.windows.retain(|w| w.window == WindowId::new(3));
            s.windows[0].membership = WorkspaceId::new(0).into();
            s.active_window = None;
            list(s, &["b", "c"]);
        });
        run(&mut f, &clock, 6);
    }
    f.shared.take();
    change(&mut f, plug);
    clock.advance(Duration::from_millis(2100));
    f.session.handle(Input::Tick).result.unwrap();
    assert!(on(&f, 3, "B"));
    let mut orders = f.shared.take();
    orders.retain(|order| order.starts_with("workspace"));
    (membership(&f, 3), orders)
}

#[test]
fn a_window_keeps_its_workspace_at_a_return() {
    assert_eq!(dock(false, true), (WorkspaceId::new(1).into(), vec![]));
}

#[test]
fn a_window_keeps_its_workspace_when_an_earlier_one_was_removed_while_undocked() {
    assert_eq!(dock(true, true), (WorkspaceId::new(0).into(), vec![]));
}

/// The extension of an earlier release does not name the workspaces.
#[test]
fn a_window_keeps_its_workspace_when_one_without_a_name_was_removed_while_undocked() {
    assert_eq!(dock(true, false), (WorkspaceId::new(0).into(), vec![]));
}

const LAPTOP: u32 = 1;
const OFFICE: u32 = 2;
const HOME: u32 = 3;

/// Two desks have their own monitor on the same port. With `asleep` the laptop changes the desk
/// without an inventory that shows it alone.
fn back_at_the_office(asleep: bool) {
    let name = |s: &mut Snapshot, desk: u32| {
        for (o, product) in s.outputs.iter_mut().zip([LAPTOP, desk]) {
            o.identity = monitor(product, 1);
        }
    };
    let mut first = snapshot();
    name(&mut first, OFFICE);
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, |s| {
        plug(s);
        name(s, HOME);
    });
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"), "no window has a place at home yet");
    if !asleep {
        change(&mut f, unplug);
        run(&mut f, &clock, 6);
        change(&mut f, plug);
    }
    change(&mut f, |s| name(s, OFFICE));
    run(&mut f, &clock, 8);
    assert!(on(&f, 3, "B") && on(&f, 1, "A"));
}

#[test]
fn the_desk_returns_after_another_desk() {
    back_at_the_office(false);
}

#[test]
fn the_desk_returns_when_the_laptop_slept_between_two_desks() {
    back_at_the_office(true);
}

/// Monitor B shows the same windows on every workspace, as GNOME does by default. Its three windows
/// have a split of their own when the laptop leaves workspace 1; it docks on workspace `dock_on`.
/// `removed`: the first workspace went while undocked.
fn dock_a_monitor_on_every_workspace(dock_on: u32, removed: bool) {
    let mut first = snapshot();
    first.windows.pop();
    for id in [3, 5, 6] {
        first
            .windows
            .push(window(id, SCREEN_B, rect(1000, 0, 600, 700)));
    }
    first.active_window = Some(WindowId::new(3));
    first.workspaces = (0..3).map(WorkspaceId::new).collect();
    first.workspace_keys = ["a", "b", "c"].map(String::from).to_vec();
    first.workspace = WorkspaceId::new(1);
    for w in &mut first.windows {
        w.membership = WorkspaceId::new(1).into();
    }
    // Workspace 0 would show the layout from before the first inventory.
    let (mut f, clock) = live(
        "layouts: [bsp]\ntessera-workspace-layouts: { \"0\": bsp }\n",
        first,
    );
    f.shared.spanning.lock().unwrap().insert(SCREEN_B);
    change(&mut f, |_| {});
    run(&mut f, &clock, 6);
    f.handle(Input::Command(Command::FlipBspSplit)).unwrap();
    run(&mut f, &clock, 6);
    let tiles = |f: &Fixture| {
        let state = f.session.state();
        let mut all = state
            .placements_for_output(output_id(&f.session, "B"))
            .unwrap();
        all.sort_by_key(|p| p.window.raw());
        all
    };
    let before = tiles(&f);
    assert_eq!(before.len(), 3);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    // The system puts the windows of a monitor that goes on the active workspace.
    change(&mut f, |s| {
        if removed {
            s.workspaces.pop();
            s.workspace_keys.remove(0);
        }
        s.workspace = WorkspaceId::new(dock_on);
        for w in &mut s.windows {
            let of_b = w.window.raw() >= 3;
            let workspace = if of_b { dock_on } else { u32::from(!removed) };
            w.membership = WorkspaceId::new(workspace).into();
        }
    });
    run(&mut f, &clock, 6);
    f.shared.take();
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    let mut orders = f.shared.take();
    orders.retain(|order| order.starts_with("workspace"));
    assert_eq!(orders, Vec::<String>::new());
    assert_eq!(tiles(&f), before);
}

#[test]
fn splits_return_to_a_monitor_on_every_workspace() {
    dock_a_monitor_on_every_workspace(1, false);
}

#[test]
fn splits_return_to_a_monitor_on_every_workspace_when_another_one_is_active() {
    dock_a_monitor_on_every_workspace(0, false);
    dock_a_monitor_on_every_workspace(2, false);
}

#[test]
fn splits_return_to_a_monitor_on_every_workspace_when_the_first_one_was_removed() {
    dock_a_monitor_on_every_workspace(0, true);
}

/// Window 3 is on monitor B when B goes away on workspace 1, and on workspace `left_on` when B
/// comes back while workspace `dock_on` is active. B shows the same windows on every workspace then,
/// and `before` says whether it did so when it went.
fn window_3_returns_to_a_monitor_on_every_workspace(before: bool, left_on: u32, dock_on: u32) {
    let mut first = snapshot();
    first.workspaces = (0..3).map(WorkspaceId::new).collect();
    first.workspace_keys = ["a", "b", "c"].map(String::from).to_vec();
    first.workspace = WorkspaceId::new(1);
    for w in &mut first.windows {
        w.membership = WorkspaceId::new(1).into();
    }
    let (mut f, clock) = live("layouts: [tall]\n", first);
    if before {
        f.shared.spanning.lock().unwrap().insert(SCREEN_B);
    }
    change(&mut f, |_| {});
    run(&mut f, &clock, 6);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    f.shared.spanning.lock().unwrap().insert(SCREEN_B);
    change(&mut f, |s| {
        s.workspace = WorkspaceId::new(dock_on);
        s.active_window = None;
        for w in &mut s.windows {
            if w.window == WindowId::new(3) {
                w.membership = WorkspaceId::new(left_on).into();
            }
        }
    });
    run(&mut f, &clock, 6);
    f.shared.take();
    change(&mut f, plug);
    run(&mut f, &clock, 20);
    let orders = f.shared.take();
    let of_workspace = orders.iter().filter(|order| order.starts_with("workspace"));
    assert_eq!(of_workspace.count(), 0, "{orders:?}");
    let shown = f.shared.inventory.lock().unwrap().clone().unwrap();
    let frame = shown.window(WindowId::new(3)).unwrap().frame;
    assert!(frame.x() >= 1000, "at {frame:?}, sent {orders:?}");
}

#[test]
fn a_window_left_on_another_workspace_returns_to_a_monitor_on_every_workspace() {
    window_3_returns_to_a_monitor_on_every_workspace(true, 1, 0);
}

#[test]
fn a_window_gets_no_workspace_on_a_monitor_that_has_none_any_more() {
    window_3_returns_to_a_monitor_on_every_workspace(false, 0, 0);
}
