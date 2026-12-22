// SPDX-License-Identifier: GPL-3.0-or-later
//! The return of windows on a system that does what Tessera asks, from the dock to the quit.
use super::common::*;
use std::time::Duration;
use tessera_backend::{BackendEvent, Snapshot, WindowId};
use tessera_core::commands::Command;
use tessera_core::geometry::Rect;
use tessera_core::model::TilingScope;
use tessera_core::observed::Observed;

fn report(f: &mut Fixture, s: Snapshot) {
    *f.shared.inventory.lock().unwrap() = Some(s);
    f.push_event(BackendEvent::OutputsChanged);
    f.session.handle(Input::Tick).result.unwrap();
}

fn settle_for(f: &mut Fixture, clock: &ManualClock, s: &Snapshot) {
    report(f, s.clone());
    for _ in 0..3 {
        clock.advance(Duration::from_secs(2));
        report(f, s.clone());
    }
}

/// Lets the session act on the live inventory for `n` seconds.
fn run(f: &mut Fixture, clock: &ManualClock, n: u64) {
    for _ in 0..n {
        clock.advance(Duration::from_secs(1));
        f.session.handle(Input::Tick).result.unwrap();
    }
}

/// Changes the live inventory and reports it.
fn change(f: &mut Fixture, edit: impl FnOnce(&mut Snapshot)) {
    edit(f.shared.inventory.lock().unwrap().as_mut().unwrap());
    f.push_event(BackendEvent::OutputsChanged);
    f.session.handle(Input::Tick).result.unwrap();
}

/// The system takes monitor B away and puts its windows on A.
fn unplug(s: &mut Snapshot) {
    s.outputs.retain(|o| o.output != SCREEN_B);
    for (i, w) in s.windows.iter_mut().enumerate() {
        if w.output == Some(SCREEN_B) {
            w.output = Some(SCREEN_A);
            w.frame = rect(15 + i as i32 * 10, 15, 600, 600);
            w.client = w.frame;
        }
    }
}

fn plug(s: &mut Snapshot) {
    s.outputs.push(snapshot().outputs.pop().unwrap());
}

fn frame(f: &Fixture, id: u64) -> tessera_core::geometry::Rect {
    let inv = f.shared.inventory.lock().unwrap();
    inv.as_ref()
        .unwrap()
        .window(WindowId::new(id))
        .unwrap()
        .frame
}

fn on(f: &Fixture, id: u64, name: &str) -> bool {
    f.session
        .state()
        .window(WindowId::new(id))
        .unwrap()
        .output()
        == output_id(&f.session, name)
}

/// A session in which the system does what Tessera asks.
fn live(config: &str, first: Snapshot) -> (Fixture, ManualClock) {
    let mut f = fixture_with(config, Some(first.clone()));
    for w in &first.windows {
        f.shared.metadata.lock().unwrap().insert(
            w.window,
            app_metadata("app", &format!("App{}", w.window.raw()), "x"),
        );
    }
    *f.shared.apply_frames.lock().unwrap() = true;
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    settle_live(&mut f, &clock);
    (f, clock)
}

fn settle_live(f: &mut Fixture, clock: &ManualClock) {
    change(f, |_| {});
    run(f, clock, 6);
}

/// When monitors only went away, a window returns only when its own monitor went away.
fn undock(between: impl FnOnce(&mut Fixture, &ManualClock)) {
    let (mut f, clock) = live("floating: ['*']\n", snapshot());
    // Laptop alone: the window of the laptop has an old place there.
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 1), rect(0, 0, 500, 800));
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    // Docked, the user moves the window of the laptop by hand and works on for a while.
    let mine = rect(200, 300, 400, 300);
    change(&mut f, |s| {
        s.windows[0].frame = mine;
        s.windows[0].client = mine;
    });
    run(&mut f, &clock, 60);
    assert_eq!(frame(&f, 1), mine);
    between(&mut f, &clock);
    change(&mut f, |s| {
        if s.outputs.len() == 2 {
            unplug(s)
        }
    });
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 1), mine, "the laptop screen never went away");
}

#[test]
fn undock_leaves_the_windows_of_the_laptop_alone() {
    undock(|_, _| {});
}

#[test]
fn undock_with_a_bouncing_plug_leaves_the_windows_of_the_laptop_alone() {
    undock(|f, clock| {
        change(f, unplug);
        clock.advance(Duration::from_millis(300));
        change(f, plug);
        clock.advance(Duration::from_millis(300));
    });
}

fn bsp_on_b(minimized: bool, flip_first: bool) {
    let mut first = snapshot();
    first.windows.pop();
    for id in [3, 5, 6] {
        first
            .windows
            .push(window(id, SCREEN_B, rect(1000, 0, 600, 700)));
    }
    first.active_window = Some(WindowId::new(3));
    let mut f = fixture_with("layouts: [bsp]\n", Some(first.clone()));
    let clock = f.manual_clock();
    settle_for(&mut f, &clock, &first);
    if flip_first {
        f.handle(Input::Command(Command::FlipBspSplit)).unwrap();
        settle_for(&mut f, &clock, &first);
    }
    if minimized {
        first.windows[4].state.iconic = Observed::Known(true);
        settle_for(&mut f, &clock, &first);
    }
    if !flip_first {
        f.handle(Input::Command(Command::FlipBspSplit)).unwrap();
        settle_for(&mut f, &clock, &first);
    }
    let b = output_id(&f.session, "B");
    let before = f.session.state().placements_for_output(b).unwrap();
    let mut laptop = first.clone();
    unplug(&mut laptop);
    settle_for(&mut f, &clock, &laptop);
    let mut back = laptop.clone();
    plug(&mut back);
    settle_for(&mut f, &clock, &back);
    let b = output_id(&f.session, "B");
    assert_eq!(f.session.state().placements_for_output(b).unwrap(), before);
}

#[test]
fn splits_return_with_every_window_open() {
    bsp_on_b(false, false);
    bsp_on_b(false, true);
}

#[test]
fn splits_return_while_a_window_of_the_monitor_is_minimized() {
    bsp_on_b(true, false);
}

#[test]
fn splits_return_when_a_window_was_minimized_after_they_were_set() {
    bsp_on_b(true, true);
}

/// `slow`: the window system answers at once and moves the windows a moment later.
fn quit_then_dock(slow: bool) {
    let mut first = snapshot();
    // Where the user opened it.
    first.windows[2].frame = rect(1100, 90, 500, 400);
    first.windows[2].client = first.windows[2].frame;
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"));
    if slow {
        for id in 1..=3 {
            f.shared
                .apply_delay
                .lock()
                .unwrap()
                .insert(WindowId::new(id), Duration::from_millis(50));
        }
    }
    f.handle(Input::Shutdown).unwrap();
    clock.advance(Duration::from_secs(1));
    // The late frames land when the driver is read again.
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    f.shared.apply_delay.lock().unwrap().clear();
    settle_live(&mut f, &clock);
    assert!(on(&f, 3, "A"));
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"), "{:?}", frame(&f, 3));
}

#[test]
fn a_window_returns_after_a_quit_and_a_start() {
    quit_then_dock(false);
}

#[test]
fn a_window_returns_after_a_quit_that_the_system_carried_out_late() {
    quit_then_dock(true);
}

fn recording_after(slot: u64) {
    let (mut f, clock) = live("layouts: [tall]\n", snapshot());
    let path = f.config.with_file_name("monitor-arrangements.json");
    run(&mut f, &clock, 6);
    std::fs::write(
        &path,
        format!(
            r#"{{"store":[],"entries":{{"{}":["App1",{{"x":0,"y":0,"width":1,"height":1}}]}}}}"#,
            slot
        ),
    )
    .unwrap();
    *f.shared.lists_every_window.lock().unwrap() = false;
    f.session = reopen(&f.config, &f.shared);
    let clock = f.manual_clock();
    settle_live(&mut f, &clock);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"));
}

/// The highest possible slot in the file must not stop the recording of every later window.
#[test]
fn a_usual_slot_in_the_file_does_not_stop_the_recording() {
    recording_after(7);
}

#[test]
fn the_highest_slot_in_the_file_does_not_stop_the_recording() {
    recording_after(u64::MAX);
}

/// The same monitor on another port: new output, new name, same identity.
#[test]
fn the_same_monitor_on_another_port_gets_its_windows() {
    for at_once in [false, true] {
        let known = |s: &mut Snapshot| {
            for (o, id) in s.outputs.iter_mut().zip(["lap", "ext"]) {
                o.identity = tessera_backend::MonitorIdentity::new("ABC", id, "1");
            }
        };
        let mut first = snapshot();
        known(&mut first);
        let (mut f, clock) = live("layouts: [tall]\n", first);
        if !at_once {
            change(&mut f, unplug);
            run(&mut f, &clock, 6);
        }
        change(&mut f, |s| {
            if at_once {
                unplug(s);
            }
            plug(s);
            known(s);
            s.outputs[1].output = tessera_backend::OutputId::new(77);
            s.outputs[1].name = "C".into();
        });
        run(&mut f, &clock, 6);
        assert!(on(&f, 3, "C"), "at once: {at_once}");
        assert!(on(&f, 1, "A") && on(&f, 2, "A"));
    }
}

/// The desk is known by the identity of its monitors. After a dock the identity comes late: the
/// places of that moment must not replace the desk, and the next dock uses it.
#[test]
fn a_late_identity_does_not_replace_the_recorded_desk() {
    let name = |s: &mut Snapshot, known: bool| {
        for (o, id) in s.outputs.iter_mut().zip(["lap", "ext"]) {
            o.identity = known
                .then(|| tessera_backend::MonitorIdentity::new("ABC", id, "1"))
                .flatten();
        }
    };
    let mut first = snapshot();
    name(&mut first, true);
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, |s| {
        plug(s);
        name(s, false);
    });
    run(&mut f, &clock, 6);
    change(&mut f, |s| name(s, true));
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"), "a late identity moves nothing");
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, |s| {
        plug(s);
        name(s, true);
    });
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"), "the desk is still known");
}

/// 256 windows are recorded and most are closed, but the system does not say which. A new window
/// takes the entry of the oldest one, not of the window that is only out of sight.
#[test]
fn a_new_window_does_not_take_the_entry_of_a_hidden_one() {
    let unknown = Observed::Unknown(tessera_core::observed::Unobserved::Unread);
    let with = |ids: &[u64]| {
        let mut s = snapshot();
        s.windows.pop();
        for &id in ids {
            s.windows
                .push(window(id, SCREEN_B, rect(1000, 0, 600, 700)));
        }
        s.elsewhere = unknown.clone();
        s
    };
    let mut f = fixture_with("layouts: [tall]\n", Some(with(&[1000])));
    let clock = f.manual_clock();
    for id in 1000..1253 {
        report(&mut f, with(&[id]));
    }
    settle_for(&mut f, &clock, &with(&[3]));
    // Window 3 goes out of sight and another one opens.
    settle_for(&mut f, &clock, &with(&[2000]));
    let mut laptop = with(&[2000]);
    unplug(&mut laptop);
    settle_for(&mut f, &clock, &laptop);
    let mut back = laptop.clone();
    plug(&mut back);
    settle_for(&mut f, &clock, &back);
    back.windows
        .push(window(3, SCREEN_A, rect(15, 15, 600, 700)));
    settle_for(&mut f, &clock, &back);
    assert!(on(&f, 3, "B"));
}

/// A window that Tessera never arranged gets no order at the quit: its present place is stored.
#[test]
fn a_window_without_a_put_back_is_found_by_the_place_it_had_at_the_quit() {
    let (mut f, clock) = live("floating: ['*']\n", snapshot());
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    {
        let mut inventory = f.shared.inventory.lock().unwrap();
        let window = &mut inventory.as_mut().unwrap().windows[2];
        window.frame = rect(300, 200, 500, 400);
        window.client = window.frame;
    }
    f.handle(Input::Shutdown).unwrap();
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    settle_live(&mut f, &clock);
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"), "{:?}", frame(&f, 3));
}

/// The laptop screen is the tiling scope. Window 3 stands on the other monitor, where Tessera never
/// arranged it, until that monitor goes away.
fn undocked_with_the_laptop_as_scope() -> (Fixture, ManualClock, Rect) {
    let own = rect(1200, 100, 400, 300);
    let mut start = snapshot();
    let mut third = start.windows.pop().unwrap();
    third.frame = own;
    third.client = own;
    let (mut f, clock) = live("layouts: [tall]\n", start);
    let scope = TilingScope::Output(output_id(&f.session, "A"));
    f.handle(Input::Command(Command::SelectScope(scope)))
        .unwrap();
    f.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(3), app_metadata("app", "App3", "x"));
    change(&mut f, |s| s.windows.push(third));
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 3), own, "Tessera leaves the other monitor alone");
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    (f, clock, own)
}

#[test]
fn quit_leaves_a_returned_window_of_a_monitor_outside_the_scope() {
    let (mut f, clock, own) = undocked_with_the_laptop_as_scope();
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 3), own, "back in its own place");
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(frame(&f, 3), own, "quit moved it");
}

#[test]
fn quit_while_undocked_puts_a_window_where_the_system_had_it() {
    let (mut f, _, _) = undocked_with_the_laptop_as_scope();
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(frame(&f, 3), rect(35, 15, 600, 600));
}

/// Tessera tiled the window on its monitor and the user made it float there.
#[test]
fn quit_puts_a_returned_window_back_where_it_was_before_tessera_arranged_it() {
    let own = rect(1200, 100, 600, 500);
    let mut first = snapshot();
    first.windows[2].frame = own;
    first.windows[2].client = own;
    first.active_window = Some(WindowId::new(3));
    let (mut f, clock) = live("layouts: [tall]\n", first);
    assert_ne!(frame(&f, 3), own, "Tessera tiled it");
    f.handle(Input::Command(Command::ToggleFloat)).unwrap();
    change(&mut f, |s| {
        s.windows[2].frame = rect(1300, 200, 500, 400);
        s.windows[2].client = s.windows[2].frame;
    });
    run(&mut f, &clock, 6);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 3), rect(1300, 200, 500, 400), "it returned");
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(frame(&f, 3), own);
}
