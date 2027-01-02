// SPDX-License-Identifier: GPL-3.0-or-later
//! What changes while the laptop is away from its desk: the workspaces, and the desk itself.
use super::*;
use rstest::rstest;
use tessera_core::WorkspaceId;
use tessera_core::conciliation::RetryPolicy;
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

/// No page told the user that the window stays, so the return still gets its window there.
#[test]
fn a_refused_move_of_a_monitor_return_is_sent_again() {
    let mut first = snapshot();
    first.workspaces = (0..3).map(WorkspaceId::new).collect();
    first.windows[2].membership = WorkspaceId::new(1).into();
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, |s| {
        unplug(s);
        s.windows[2].membership = WorkspaceId::new(0).into();
    });
    run(&mut f, &clock, 6);
    let sent = |f: &Fixture| {
        let mut orders = f.shared.take();
        orders.retain(|order| order.starts_with("workspace"));
        orders
    };
    sent(&f);
    change(&mut f, plug);
    *f.shared.faults.fail_workspace_move.lock().unwrap() = Some(WindowId::new(3));
    clock.advance(Duration::from_millis(2100));
    assert!(f.handle(Input::Tick).is_err(), "the move is refused");
    assert_eq!(sent(&f), ["workspace:3:1"]);
    assert_eq!(membership(&f, 3), WorkspaceId::new(1).into());

    *f.shared.faults.fail_workspace_move.lock().unwrap() = None;
    clock.advance(RetryPolicy::default().settle_timeout);
    f.handle(Input::Tick).unwrap();
    assert_eq!(sent(&f), ["workspace:3:1"]);
}

#[test]
fn a_refused_frame_of_a_monitor_return_is_sent_again() {
    let (mut f, clock) = live("layouts: [tall]\n", snapshot());
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    f.shared.take();
    change(&mut f, plug);
    *f.shared.faults.deny_geometry_window.lock().unwrap() = Some(WindowId::new(3));
    clock.advance(Duration::from_millis(2100));
    f.handle(Input::Tick).unwrap();
    assert!(
        f.shared
            .take()
            .iter()
            .any(|line| line == "geometry-denied:3")
    );
    assert!(on(&f, 3, "B"), "the automatic output intent remains");

    *f.shared.faults.deny_geometry_window.lock().unwrap() = None;
    clock.advance(RetryPolicy::default().settle_timeout);
    f.handle(Input::Tick).unwrap();
    let log = f.shared.take();
    assert!(
        log.iter().any(|line| line.starts_with("geometry:3:")),
        "{log:?}"
    );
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

const SCREEN_C: tessera_backend::OutputId = tessera_backend::OutputId::new(77);
const SCREEN_D: tessera_backend::OutputId = tessera_backend::OutputId::new(78);

/// The two monitors, and C and D to the right of them.
fn four_monitors() -> Snapshot {
    let mut desk = snapshot();
    for (output, name, x) in [(SCREEN_C, "C", 2000), (SCREEN_D, "D", 3000)] {
        let mut added = desk.outputs[1].clone();
        added.output = output;
        added.name = name.into();
        added.frame = Some(rect(x, 0, 1000, 800));
        desk.outputs.push(added);
    }
    desk
}

/// Makes window 3 slow: a request for it goes out and shows nothing yet.
fn slow_window_3(f: &Fixture) {
    let pending = &f.shared.pending_confirmation;
    let mut pending = pending.lock().unwrap();
    pending.insert(WindowId::new(3), Duration::from_secs(1));
}

/// The desktop puts window 3 on C by itself, clear of every place Tessera asked for.
fn put_window_3_on_c(s: &mut Snapshot) {
    s.windows[2].output = Some(SCREEN_C);
    s.windows[2].frame = rect(2300, 100, 400, 300);
    s.windows[2].client = s.windows[2].frame;
}

/// While a monitor returns, the desktop moves windows by itself. A window it puts on a third
/// monitor is not taken for one the user moved, and still comes home.
#[test]
fn a_window_the_desktop_moves_during_a_monitor_return_still_comes_home() {
    let (mut f, clock) = live("layouts: [tall]\n", four_monitors());
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"));

    slow_window_3(&f);
    f.shared.take();
    change(&mut f, plug);
    let sent = (0..30).any(|_| {
        clock.advance(Duration::from_millis(100));
        f.tick().iter().any(|line| line.starts_with("geometry:3:"))
    });
    assert!(sent, "the return orders the window home");
    put_window_3_on_c(f.shared.inventory.lock().unwrap().as_mut().unwrap());
    let frame_on_c = frame(&f, 3);
    f.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(3),
        frame: frame_on_c,
    });
    f.tick();
    f.shared.pending_confirmation.lock().unwrap().clear();
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"), "{:?}", frame(&f, 3));
    assert_eq!(frame(&f, 3), rect(1000, 0, 1000, 800));
}

/// A monitor leaves while window 3 is on its way from B to A, and the desktop puts the window on
/// C: the order is tried again, whether the monitor it came from left or another one.
#[rstest]
#[case::the_monitor_it_came_from(SCREEN_B)]
#[case::another_monitor(SCREEN_D)]
fn an_order_in_flight_when_a_monitor_leaves_is_tried_again(
    #[case] leaves: tessera_backend::OutputId,
) {
    let (mut f, clock) = live("layouts: [tall]\n", four_monitors());
    slow_window_3(&f);
    f.shared.take();
    let a = output_id(&f.session, "A");
    f.handle(Input::Command(Command::MoveWindowToOutput {
        window: WindowId::new(3),
        output: a,
    }))
    .unwrap();
    let sent = f.tick();
    assert!(
        sent.iter().any(|line| line.starts_with("geometry:3:")),
        "{sent:?}"
    );
    change(&mut f, |s| {
        s.outputs.retain(|output| output.output != leaves);
        put_window_3_on_c(s);
    });
    f.shared.pending_confirmation.lock().unwrap().clear();
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"), "{:?}", frame(&f, 3));
    assert!(frame(&f, 3).x() < 1000, "{:?}", frame(&f, 3));
}

/// A window ordered to another monitor that has not moved yet keeps its planned monitor and
/// its retry budget, so the second attempt moves it once it listens.
#[test]
fn a_window_ordered_to_another_monitor_that_has_not_moved_yet_keeps_its_retry_budget() {
    let (mut f, clock) = live("layouts: [tall]\n", four_monitors());
    slow_window_3(&f);
    f.shared.take();
    let a = output_id(&f.session, "A");
    f.handle(Input::Command(Command::MoveWindowToOutput {
        window: WindowId::new(3),
        output: a,
    }))
    .unwrap();
    let first = f.tick();
    assert!(
        first.iter().any(|line| line.starts_with("geometry:3:")),
        "{first:?}"
    );
    assert!(on(&f, 3, "A"));

    f.shared.pending_confirmation.lock().unwrap().clear();
    clock.advance(Duration::from_secs(1));
    let retry = f.tick();
    assert!(
        retry.iter().any(|line| line.starts_with("geometry:3:")),
        "{retry:?}"
    );
    run(&mut f, &clock, 2);
    assert!(on(&f, 3, "A"), "{:?}", frame(&f, 3));
    assert!(frame(&f, 3).x() < 1000, "{:?}", frame(&f, 3));
}
