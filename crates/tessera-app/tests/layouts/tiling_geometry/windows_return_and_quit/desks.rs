// SPDX-License-Identifier: GPL-3.0-or-later
//! What changes while the laptop is away from its desk: the workspaces, and the desk itself.
use super::*;
use tessera_backend::MonitorIdentity;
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

/// Two desks have their own monitor on the same port. With `asleep` the laptop changes the desk
/// without an inventory that shows it alone.
fn back_at_the_office(asleep: bool) {
    let name = |s: &mut Snapshot, desk: &str| {
        for (o, id) in s.outputs.iter_mut().zip(["laptop", desk]) {
            o.identity = MonitorIdentity::new("ABC", id, "1");
        }
    };
    let mut first = snapshot();
    name(&mut first, "office");
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, |s| {
        plug(s);
        name(s, "home");
    });
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"), "no window has a place at home yet");
    if !asleep {
        change(&mut f, unplug);
        run(&mut f, &clock, 6);
        change(&mut f, plug);
    }
    change(&mut f, |s| name(s, "office"));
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
