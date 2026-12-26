// SPDX-License-Identifier: GPL-3.0-or-later
//! A place belongs to the application it was recorded for, not to the number of its window.
use super::*;

fn name(f: &mut Fixture, id: u64, class: &str) {
    let id = WindowId::new(id);
    let metadata = app_metadata("app", class, "x");
    f.shared.metadata.lock().unwrap().insert(id, metadata);
    f.push_event(BackendEvent::WindowMetadataChanged(id));
}

/// While undocked, a floating window of another application gets the number of a closed one,
/// after `names` in turn.
fn reuse(names: &[&str]) {
    let (mut f, clock) = live("floating: ['*']\n", snapshot());
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    let new = rect(400, 400, 300, 300);
    for class in names {
        name(&mut f, 3, class);
        change(&mut f, |s| {
            s.windows[2].frame = new;
            s.windows[2].client = new;
        });
        run(&mut f, &clock, 6);
    }
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 3), new);
}

/// The system hands a new window the number of a closed one before Tessera looks.
#[test]
fn a_reused_window_number_does_not_inherit_a_place() {
    reuse(&["Other"]);
}

#[test]
fn a_reused_window_number_whose_name_comes_late_does_not_inherit_a_place() {
    reuse(&["", "Other"]);
}

#[test]
fn a_window_named_late_keeps_its_place() {
    let mut first = snapshot();
    let mut late = first.windows[2].clone();
    late.window = WindowId::new(4);
    late.frame = rect(1200, 100, 300, 300);
    late.client = late.frame;
    first.windows.push(late.clone());
    let (mut f, clock) = live("floating: ['*']\n", first);
    name(&mut f, 4, "");
    // A new entry without a name: the window closes and comes again.
    change(&mut f, |s| drop(s.windows.pop()));
    run(&mut f, &clock, 6);
    change(&mut f, |s| s.windows.push(late.clone()));
    run(&mut f, &clock, 6);
    change(&mut f, unplug);
    run(&mut f, &clock, 6);
    name(&mut f, 4, "Late");
    run(&mut f, &clock, 6);
    change(&mut f, plug);
    run(&mut f, &clock, 6);
    assert_eq!(frame(&f, 4), late.frame);
}
