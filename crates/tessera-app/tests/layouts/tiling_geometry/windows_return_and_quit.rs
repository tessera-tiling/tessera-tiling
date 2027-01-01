// SPDX-License-Identifier: GPL-3.0-or-later
//! The return of windows on a system that does what Tessera asks, from the dock to the quit.
use super::common::*;
use super::monitor;

#[path = "windows_return_and_quit/desks.rs"]
mod desks;
#[path = "windows_return_and_quit/open_reader.rs"]
mod open_reader;
#[path = "windows_return_and_quit/reused_number.rs"]
mod reused_number;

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
    f.windows_went_back();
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

/// A session that waited for the desktop from its start leaves both files as they are at the
/// quit. `answers`: the desktop can be read again when the user quits.
fn quit_while_waiting(answers: bool, relaunch: bool) {
    use tessera_config::first_frames::{Entry, save};
    let (mut f, clock) = live("layouts: [tall]\n", snapshot());
    run(&mut f, &clock, 6);
    f.handle(Input::Shutdown).unwrap();
    let places = f.config.with_file_name("monitor-arrangements.json");
    let frames = f.config.with_file_name("first-frames.json");
    let first = tessera_core::observed::InitialFrame {
        frame: rect(90, 90, 500, 500),
        extents: None,
    };
    let entry = Entry {
        class: "App1".into(),
        last: rect(7, 7, 300, 300),
        before_order: None,
        first,
        user_float: None,
        own_size: None,
    };
    save(&frames, &[entry]).unwrap();
    let read = || [&places, &frames].map(|path| std::fs::read_to_string(path).unwrap());
    let before = read();
    assert!(before[0].contains("App1"), "{}", before[0]);

    *f.shared.faults.no_inventory.lock().unwrap() = true;
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        f.handle(Input::Tick).unwrap();
    }
    if relaunch {
        f.handle(Input::Command(Command::Relaunch)).unwrap();
    }
    *f.shared.faults.no_inventory.lock().unwrap() = !answers;
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(read(), before, "answers {answers}, relaunch {relaunch}");
}

#[test]
fn a_quit_before_the_desktop_answers_keeps_the_places_of_the_windows() {
    quit_while_waiting(false, false);
    quit_while_waiting(false, true);
}

#[test]
fn a_quit_in_the_moment_the_desktop_answers_keeps_the_places_of_the_windows() {
    quit_while_waiting(true, false);
}

/// Window 3 did not come back after a start: only a quit that can read the desktop forgets it.
#[test]
fn a_quit_after_a_lost_connection_keeps_the_place_of_a_missing_window() {
    for lost in [false, true] {
        let (mut f, clock) = live("layouts: [tall]\n", snapshot());
        run(&mut f, &clock, 6);
        *f.shared.lists_every_window.lock().unwrap() = false;
        f.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .windows
            .retain(|w| w.window != WindowId::new(3));
        f.session = reopen(&f.config, &f.shared);
        f.session.set_clock(Box::new(clock.clone()));
        settle_live(&mut f, &clock);
        *f.shared.faults.fail_snapshot.lock().unwrap() = lost;
        assert_eq!(f.session.handle(Input::Shutdown).result.is_ok(), !lost);
        let path = f.config.with_file_name("monitor-arrangements.json");
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("App1"), "{text}");
        assert_eq!(text.contains("App3"), lost, "{text}");
    }
}

/// Another program can hold the file for a moment, as Windows then refuses to replace it.
#[test]
fn a_failed_save_of_the_places_is_tried_again_without_a_change() {
    for quit in [false, true] {
        let (mut f, clock) = live("floating: ['*']\n", snapshot());
        let path = f.config.with_file_name("monitor-arrangements.json");
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let (_, log) = capture_logs("warn", || {
            change(&mut f, |s| {
                s.windows[0].frame = rect(200, 300, 411, 300);
                s.windows[0].client = s.windows[0].frame;
            });
            run(&mut f, &clock, 200);
        });
        assert_eq!(log.matches("Cannot save").count(), 1, "{log}");

        std::fs::remove_dir(&path).unwrap();
        if quit {
            f.handle(Input::Shutdown).unwrap();
        } else {
            run(&mut f, &clock, 65);
        }
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("411"), "quit {quit}: {text}");
    }
}

/// After a start the identity of the monitors comes late, while a save waits for its next try.
#[test]
fn a_late_identity_keeps_a_failed_save_and_the_recorded_desk() {
    let name = |s: &mut Snapshot, known: bool| {
        for (o, product) in s.outputs.iter_mut().zip([1, 2]) {
            o.identity = monitor(product, 1).filter(|_| known);
        }
    };
    let mut first = snapshot();
    name(&mut first, true);
    let (mut f, clock) = live("floating: ['*']\n", first);
    name(f.shared.inventory.lock().unwrap().as_mut().unwrap(), false);
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    settle_live(&mut f, &clock);

    let path = f.config.with_file_name("monitor-arrangements.json");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    change(&mut f, |s| {
        s.windows[2].output = Some(SCREEN_A);
        s.windows[2].frame = rect(200, 300, 411, 300);
        s.windows[2].client = s.windows[2].frame;
    });
    run(&mut f, &clock, 6);
    change(&mut f, |s| name(s, true));
    std::fs::remove_dir(&path).unwrap();
    run(&mut f, &clock, 65);
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("411"), "{text}");

    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    change(&mut f, |s| {
        plug(s);
        name(s, true);
    });
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"), "the desk with names is still known");
}

/// An X11 window that is hidden and shown again is missing in one read.
#[test]
fn a_window_that_is_missing_in_one_read_keeps_its_recorded_place() {
    let (mut f, clock) = live("floating: ['*']\n", snapshot());
    let mut hidden = None;
    change(&mut f, |s| {
        let i = s.windows.iter().position(|w| w.window == WindowId::new(3));
        hidden = Some(s.windows.remove(i.unwrap()));
    });
    clock.advance(Duration::from_millis(500));
    change(&mut f, |s| s.windows.extend(hidden));
    run(&mut f, &clock, 6);
    let before = frame(&f, 3);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "A"));
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"));
    assert_eq!(frame(&f, 3), before);
}

/// The same monitor on another port: new output, new name, same identity.
#[test]
fn the_same_monitor_on_another_port_gets_its_windows() {
    for at_once in [false, true] {
        let known = |s: &mut Snapshot| {
            for (o, product) in s.outputs.iter_mut().zip([1, 2]) {
                o.identity = monitor(product, 1);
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
/// monitor on a known port counts as the last one there, so its windows return at once, and the
/// identity then moves nothing.
#[test]
fn a_late_identity_does_not_replace_the_recorded_desk() {
    let name = |s: &mut Snapshot, known: bool| {
        for (o, product) in s.outputs.iter_mut().zip([1, 2]) {
            o.identity = monitor(product, 1).filter(|_| known);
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
    assert!(on(&f, 3, "B"), "the port was enough");
    change(&mut f, |s| name(s, true));
    run(&mut f, &clock, 6);
    assert!(on(&f, 3, "B"), "a late identity moves nothing");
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

/// Whether the system refuses every frame of window `id`.
fn refuse(f: &Fixture, id: u64, refused: bool) {
    let mut answers = f.shared.geometry_answers.lock().unwrap();
    let id = WindowId::new(id);
    if refused {
        answers.insert(id, tessera_backend::GeometryStatus::Rejected);
    } else {
        answers.remove(&id);
    }
}

/// The user put the windows back, one of them did not follow, and then its monitor returned.
#[test]
fn a_put_back_that_did_not_end_leaves_the_return_and_the_quit_alone() {
    let own = rect(1200, 100, 600, 500);
    let floated = rect(1300, 200, 500, 400);
    let mut first = snapshot();
    first.windows[2].frame = own;
    first.windows[2].client = own;
    first.active_window = Some(WindowId::new(3));
    let (mut f, clock) = live("layouts: [tall]\n", first);
    f.handle(Input::Command(Command::ToggleFloat)).unwrap();
    change(&mut f, |s| {
        s.windows[2].frame = floated;
        s.windows[2].client = floated;
    });
    run(&mut f, &clock, 6);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    refuse(&f, 3, true);
    f.handle(Input::Command(Command::RestoreWindowPositions))
        .unwrap_err();
    run(&mut f, &clock, 1);
    refuse(&f, 3, false);
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 3), floated, "it returned");
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(frame(&f, 3), own);
}

/// The same with a new layout instead of a monitor.
#[test]
fn a_put_back_that_did_not_end_leaves_a_new_layout_and_the_quit_alone() {
    let own = rect(100, 90, 600, 500);
    let mut first = snapshot();
    first.windows[1].frame = own;
    first.windows[1].client = own;
    let (mut f, clock) = live("layouts: [tall, wide]\n", first);
    let tall = frame(&f, 2);
    refuse(&f, 2, true);
    f.handle(Input::Command(Command::RestoreWindowPositions))
        .unwrap_err();
    run(&mut f, &clock, 1);
    refuse(&f, 2, false);
    let wide = tessera_core::layout::LayoutId::Wide;
    f.handle(Input::Command(Command::EnableTiling)).unwrap();
    f.handle(Input::Command(Command::SelectLayout(wide)))
        .unwrap();
    run(&mut f, &clock, 6);
    assert!(![tall, own].contains(&frame(&f, 2)), "the new layout");
    f.handle(Input::Shutdown).unwrap();
    assert_eq!(frame(&f, 2), own);
}

/// A window that could not return yet and that a saved session placed stays where the session put it.
#[test]
fn a_window_that_a_saved_session_placed_does_not_return_later() {
    use tessera_core::saved_session::{SavedSession, SessionName, SlotPlacement};
    let minimize = |s: &mut Snapshot, on| s.windows[2].state.iconic = Observed::Known(on);
    for restored in [false, true] {
        let (mut f, clock) = live("layouts: [tall]\n", snapshot());
        change(&mut f, unplug);
        run(&mut f, &clock, 6);
        change(&mut f, |s| {
            plug(s);
            minimize(s, true);
        });
        run(&mut f, &clock, 6);
        assert!(on(&f, 3, "A"), "a minimized window waits");
        if restored {
            let name = SessionName::new("desk").unwrap();
            let mut saved = SavedSession::capture(f.session.state(), name, 0, false, None);
            saved.entries.retain(|entry| entry.app.value == "App3");
            assert_eq!(saved.entries.len(), 1);
            saved.entries[0].slot = SlotPlacement::Tiled { order: 0 };
            let launcher = tessera_app_test_support::launcher::FakeLauncher::default();
            f.session.with_feature_access(tessera_app::uniform_state(
                tessera_app::FeatureGate::Available,
            ));
            f.session
                .start_restore(saved, std::rc::Rc::new(launcher), false)
                .unwrap();
        }
        f.shared.take();
        change(&mut f, |s| minimize(s, false));
        run(&mut f, &clock, 6);
        let sent = requested_frames(&f.shared.take());
        let returned = sent.iter().any(|&(id, x, ..)| id == 3 && x >= 1000);
        assert_eq!(returned, !restored, "{sent:?}");
    }
}

/// The script of the laptop's layout still computes when the other monitor is back. A window that
/// the system moved meanwhile waits for the answer: the frames from before the dock are over.
#[test]
fn frames_from_before_the_dock_are_not_sent_again_while_the_script_computes() {
    use tessera_app::{EvaluationOutcome, LayoutResult};
    use tessera_app_test_support::{FakeCustomLayouts, LayoutAnswers};
    let (mut f, clock, own) = undocked_with_the_laptop_as_scope();
    let answers = LayoutAnswers::default();
    let layouts = FakeCustomLayouts::with_scripts(&[("spiral", "x")]).answered_by(&answers);
    f.session.install_custom_layouts(Box::new(layouts));
    f.handle(Input::Tray(
        tessera_ui::tray::TrayAction::SelectCustomLayout("spiral".into()),
    ))
    .unwrap();
    let row = |id: u64| rect(0, (id as i32 - 1) * 250, 1000, 250);
    let placements = [1, 2, 3].map(|id| tessera_core::layout::Placement {
        window: WindowId::new(id),
        frame: row(id),
    });
    answers.lock().unwrap().push((
        output_id(&f.session, "A"),
        LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: placements.to_vec(),
            state: None,
        }),
    ));
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 3), row(3), "the script placed it");
    let moved = rect(15, 15, 600, 600);
    change(&mut f, |s| {
        plug(s);
        s.windows[0].frame = moved;
        s.windows[0].client = moved;
    });
    run(&mut f, &clock, 6);
    assert!(f.session.pending_custom_layouts() > 0, "still computing");
    assert_eq!(frame(&f, 3), own);
    assert_eq!(frame(&f, 1), moved);
}

fn ignored_quit() -> (Fixture, ManualClock, Rect) {
    let mut first = snapshot();
    first.windows[2].frame = rect(1100, 90, 500, 400);
    first.windows[2].client = first.windows[2].frame;
    let (mut f, clock) = live("layouts: [tall]\n", first);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    let stayed = frame(&f, 3);
    f.shared.take();
    // Window 3 does not keep the frame the quit asks for.
    *f.shared.windows_go_back.lock().unwrap() = true;
    f.handle(Input::Shutdown).unwrap();
    *f.shared.windows_go_back.lock().unwrap() = false;
    let (_, x, y, width, height) = requested_frames(&f.shared.take())
        .into_iter()
        .find(|&(id, ..)| id == 3)
        .unwrap();
    let target = Rect::new(x, y, width, height).unwrap();
    assert_ne!(target, stayed);
    assert_eq!(frame(&f, 3), stayed);
    (f, clock, target)
}

fn restart_and_dock(f: &mut Fixture, clock: &ManualClock) {
    f.session = reopen(&f.config, &f.shared);
    f.session.set_clock(Box::new(clock.clone()));
    settle_live(f, clock);
    change(f, plug);
    run(f, clock, 6);
}

#[test]
fn a_window_that_ignored_the_quit_returns_after_the_next_start() {
    let (mut f, clock, _) = ignored_quit();
    restart_and_dock(&mut f, &clock);
    assert!(on(&f, 3, "B"));
}

fn another_app3(f: &Fixture, id: u64, place: Rect) {
    f.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(id), app_metadata("app", "App3", "x"));
    f.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .push(window(id, SCREEN_A, place));
}

#[test]
fn the_requested_frame_wins_even_when_the_other_window_is_seen_first() {
    for duplicate in [false, true] {
        let (mut f, clock, target) = ignored_quit();
        another_app3(&f, 4, target);
        if duplicate {
            another_app3(&f, 5, frame(&f, 3));
        }
        restart_and_dock(&mut f, &clock);
        assert!(on(&f, 4, "B"));
        assert!(on(&f, 3, "A"));
        if duplicate {
            assert!(on(&f, 5, "A"));
        }
    }
}

#[test]
fn two_windows_at_the_last_shown_frame_cannot_claim_the_same_entry() {
    let (mut f, clock, _) = ignored_quit();
    another_app3(&f, 4, frame(&f, 3));
    restart_and_dock(&mut f, &clock);
    assert!(on(&f, 3, "A") && on(&f, 4, "A"));
}

#[path = "windows_return_and_quit/undo_renumber.rs"]
mod undo_renumber;
