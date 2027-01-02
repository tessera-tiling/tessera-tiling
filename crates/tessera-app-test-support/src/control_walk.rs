// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives the Preferences window over a running session, one control at a time: the reader's
//! input goes through the window controller and the change callback of the running app, and the
//! effect is read back from the page, from the windows of the fake desktop, from the page opened
//! again and from a second session started on the saved file.
//!
//! [`walk_page`] finds the controls in the tree of a page, so a control that is added to a page is
//! walked with no change here.

pub mod actions;
mod bench;
mod desk;
mod inputs;
pub mod layout_card;
#[cfg(test)]
mod problems;
mod undo;
mod unsaved;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tessera_app::wiring::preferences_model;
use tessera_core::WorkspaceId;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::{ArrangementChoice, ChangeFailure, PreferencesChange};

pub use bench::Bench;
use bench::leaves_the_process;
pub use desk::Desk;
use inputs::{Step, shown};
pub use inputs::{inputs, skip_reason};
pub use undo::{
    undo_a_change_that_failed_once_saved, undo_from_another_workspace, undo_preserves_unread_edit,
};

/// How a control fails the reader.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Fault {
    /// The input asks the session for nothing, changes nothing on the page and says nothing.
    Dead,
    /// The page does not show the value the reader just gave.
    NotShown,
    /// The page opened again does not show it.
    NotShownAgain,
    /// A session started from the saved file does not show it.
    NotSaved,
    /// A session started from the saved file puts the windows elsewhere, or follows another
    /// policy, than the session the reader changed.
    NotInForce,
    /// The control moves windows in the shared arrangement and none with one per monitor.
    IdlePerMonitor,
    /// The session refused the change and the window does not say so.
    RefusedInSilence,
    /// The file cannot be written, and the control goes back to the value it had.
    NotKept,
    /// The file cannot be written, and the page offers other controls than the value it then
    /// shows calls for.
    DependentsBehind,
}

/// What the walk of the pages came to.
#[derive(Default)]
pub struct Walk {
    pub driven: usize,
    /// Each fault with the path of its control; `per monitor:` marks those that only the
    /// arrangement with one layout per monitor has.
    pub faults: BTreeSet<(String, Fault)>,
    /// Each setting the walk found a row for.
    pub settings: BTreeSet<&'static str>,
    /// Settings that received an input in at least one state of the walk.
    pub exercised: BTreeSet<&'static str>,
    /// Each control that sent a change, and whether one of its changes moved a window.
    moved: BTreeMap<String, bool>,
}

/// Walks the page of the application while the system waits for a permission to start at login.
pub fn walk_approval(desk: Desk) -> Walk {
    let desk = Desk {
        approval_required: true,
        ..desk
    };
    walk_arranged(desk, SectionId::Application, (0, 1))
}

/// Turns the tiling over with the switch in the header of the window, which no page holds.
pub fn walk_header(desk: Desk) -> BTreeSet<Fault> {
    let running = desk.set_up();
    let mut header = Bench::open(&running, SectionId::About);
    let enabled = |b: &Bench| preferences_model(&b.app.borrow()).tiling_enabled;
    let wanted = !enabled(&header);
    let id = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
        .child("window")
        .child("header")
        .keyed("row", ControlId::Tiling.id());
    header.edit(&(id, Edit::Toggle(wanted)));
    header.settle();
    let mut faults = BTreeSet::new();
    if enabled(&header) != wanted {
        faults.insert(Fault::Dead);
    }
    drop(header);
    if enabled(&Bench::open(&running, SectionId::About)) != wanted {
        faults.insert(Fault::NotSaved);
    }
    faults
}

/// Walks a whole page, in the shared arrangement and in the one per monitor.
pub fn walk_page(desk: Desk, section: SectionId) -> Walk {
    walk_part(desk, section, (0, 1))
}

/// Walks the part `part.0` of the `part.1` parts of a page, as [`walk_page`] does. Each part drives
/// the controls of the open page. The controls that one step leads to are dealt out to the parts,
/// and what those lead to belongs to their part.
pub fn walk_part(desk: Desk, section: SectionId, part: (usize, usize)) -> Walk {
    let per_monitor = Desk {
        arrangement: ArrangementChoice::IndependentPerOutput,
        ..desk
    };
    let (mut shared, per_monitor) = std::thread::scope(|threads| {
        let other = threads.spawn(|| walk_arranged(per_monitor, section, part));
        (
            walk_arranged(desk, section, part),
            other.join().expect("the page is walked"),
        )
    });
    let idle = shared
        .moved
        .iter()
        .filter(|(control, moved)| **moved && per_monitor.moved.get(*control) == Some(&false))
        .map(|(control, _)| (control.clone(), Fault::IdlePerMonitor));
    let only_per_monitor = per_monitor
        .faults
        .difference(&shared.faults)
        .map(|(control, fault)| (format!("per monitor: {control}"), *fault));
    let more: Vec<_> = idle.chain(only_per_monitor).collect();
    shared.faults.extend(more);
    shared.driven += per_monitor.driven;
    shared.settings.extend(per_monitor.settings);
    shared.exercised.extend(per_monitor.exercised);
    shared
}

/// The control `id` as the faults name it.
fn path(id: &NodeId) -> String {
    let id = id.to_string();
    id.rsplit_once("/content/")
        .map_or(id.clone(), |(_, under)| under.to_owned())
}

fn walk_arranged(desk: Desk, section: SectionId, (part, parts): (usize, usize)) -> Walk {
    let mut found = Walk::default();
    let mut walked = BTreeSet::new();
    // Each place is what the reader did to get there: a sheet opened, a row selected.
    let mut places: Vec<Vec<Step>> = vec![Vec::new()];
    while let Some(place) = places.pop() {
        let running = desk.set_up();
        let mut at_place = Bench::open(&running, section);
        place.iter().for_each(|step| at_place.edit(step));
        // Native entry peers keep their own text. Replay the draft before pressing
        // its action, whose submitted value is checked by the page scenario.
        let mut place = place;
        if matches!(section, SectionId::Contributed(_)) {
            for node in at_place
                .tree()
                .nodes()
                .filter(|n| n.enabled && n.kind == NodeKind::TextField)
            {
                let (edit, _) = inputs(node).pop().expect("editable draft field");
                let step = (node.id.clone(), edit);
                at_place.edit(&step);
                found.exercised.extend(
                    node.id
                        .key("row")
                        .and_then(ControlId::parse)
                        .map(ControlId::id),
                );
                if walked.insert(node.id.clone()) {
                    found.driven += 1;
                }
                place.push(step);
            }
        }
        for node in at_place.tree().nodes() {
            // Every part walks the open page. Deal out the controls one step away by node path.
            if parts > 1
                && place.len() == 1
                && path(&node.id).bytes().map(usize::from).sum::<usize>() % parts != part
            {
                // One that is off here can come on in a place of this part.
                if node.enabled {
                    walked.insert(node.id.clone());
                }
                continue;
            }
            let setting = node.id.key("row").and_then(ControlId::parse);
            found.settings.extend(setting.map(ControlId::id));
            // A disabled peer cannot receive input. Leave it unvisited until
            // a later state enables it. Replayed paths share the same node id.
            if !node.enabled || !walked.insert(node.id.clone()) {
                continue;
            }
            let edits = inputs(node);
            if edits.is_empty() {
                assert!(
                    inputs::skip_reason(node).is_some(),
                    "{section:?}: undriven {} {:?}",
                    node.id,
                    node.kind
                );
                continue;
            }
            found.driven += 1;
            for (edit, wanted) in edits {
                let step = (node.id.clone(), edit);
                found.exercised.extend(setting.map(ControlId::id));
                let led_on = try_control(desk, section, &place, node, &step, wanted, &mut found);
                if led_on {
                    places.push([place.clone(), vec![step]].concat());
                }
            }
        }
    }
    assert!(found.driven > 0, "{section:?}: no control driven");
    found
}

/// Does `step` at `place` and records in `found` what is wrong with it. Answers whether the
/// reader can now act on a control that was not there, or was disabled, before.
fn try_control(
    desk: Desk,
    section: SectionId,
    place: &[Step],
    node: &TreeNode,
    step: &Step,
    wanted: Option<String>,
    found: &mut Walk,
) -> bool {
    let running = desk.set_up();
    let mut bench = Bench::open(&running, section);
    bench.sent.clear();
    let mut repeats = true;
    for step in place {
        let sent = bench.sent.len();
        bench.edit(step);
        repeats &= step.1 != Edit::Press || bench.sent.len() == sent;
    }
    bench.settle();
    let control = path(&node.id);
    let before = (bench.tree(), bench.enabled(), running.frames());
    bench.sent.clear();
    bench.asked.clear();

    bench.edit(step);
    let restores_size = node.id.key("question") == Some("restore-page")
        && bench
            .sent
            .iter()
            .any(|(c, _)| matches!(c, PreferencesChange::SetRules(_)));
    let redrawn = bench.tree() != before.0;
    // The other arrangement has a walk of its own.
    let rearranged = bench
        .sent
        .iter()
        .any(|(change, _)| matches!(change, PreferencesChange::SetArrangement(_)));
    let led_on =
        !rearranged && bench.window.shown() == section && !bench.enabled().is_subset(&before.1);
    let told = redrawn || !bench.asked.is_empty() || bench.window.notices().band().is_some();
    let refused = bench.sent.iter().any(|(_, answer)| answer.is_err());
    let sent = !bench.sent.is_empty();
    let away = bench
        .sent
        .iter()
        .any(|(change, _)| leaves_the_process(change));
    // A row or a card is a control only when it holds a value or opens something.
    let pressable = !matches!(node.kind, NodeKind::Card | NodeKind::ListRow);
    let mut fault = |fault| {
        found.faults.insert((control.clone(), fault));
    };
    let unmoved = wanted.is_some() && bench.shown(&node.id) == shown(node);
    if refused || (!sent && told && unmoved) {
        if !told {
            fault(Fault::RefusedInSilence);
        }
        return false;
    }
    if !sent && !told {
        if pressable {
            fault(Fault::Dead);
        }
        return false;
    }
    if away {
        return false;
    }
    let setting = node.id.key("row").and_then(ControlId::parse).is_some();
    if !sent && setting && wanted.is_some() {
        fault(Fault::NotSaved);
    }
    // A value of the page itself (a search, a filter, a draft) lasts as long as the page.
    let checks = wanted.is_some() && bench.tree().get(&node.id).is_some();
    if checks && bench.shown(&node.id) != wanted {
        fault(Fault::NotShown);
    }
    if !sent {
        return led_on;
    }
    if checks && !rearranged {
        unsaved::unsaved_faults(desk, section, place, step, &wanted, &bench, &mut fault);
    }
    // A place reached by a removal cannot be reached twice: its values are not read again.
    let checks = checks && repeats;
    bench.settle();
    let elsewhere = if section == SectionId::About {
        SectionId::Mouse
    } else {
        SectionId::About
    };
    bench.input(WindowInput::SectionPicked(elsewhere));
    bench.input(WindowInput::SectionPicked(section));
    place.iter().for_each(|step| bench.edit(step));
    if checks && bench.shown(&node.id) != wanted {
        fault(Fault::NotShownAgain);
    }
    let changed = running.engine();
    let policy = Arc::clone(&bench.app.borrow().state().policy);
    drop(bench);

    // The default threshold can lie between the natural and tiled dimensions.
    // Size rules classify on the first observed (untiled) frame. Start the
    // second session with the same input, not the first session’s tiled output.
    let restart;
    let running = if restores_size {
        restart = desk.set_up();
        std::fs::copy(&running.config, &restart.config).unwrap();
        &restart
    } else {
        &running
    };
    let mut later = Bench::open(running, section);
    later.settle();
    if running.engine() != changed || later.app.borrow().state().policy != policy {
        fault(Fault::NotInForce);
    }
    place.iter().for_each(|step| later.edit(step));
    if checks && later.shown(&node.id) != wanted {
        fault(Fault::NotSaved);
    }
    *found.moved.entry(control).or_default() |= changed.0 != before.2;
    led_on
}

/// Each edit starts with its own file. A fresh bench reads back the inverse
/// from that file, independently of the page that submitted it.
pub fn undo_every_control(desk: Desk) -> BTreeSet<String> {
    let mut checked = BTreeSet::new();
    for &section in SectionId::all() {
        let fixture = desk.set_up();
        let sample = Bench::open(&fixture, section);
        for node in sample.tree().nodes().filter(|n| n.enabled) {
            let Some(k) = node.id.key("row").and_then(ControlId::parse) else {
                continue;
            };
            for (edit, wanted) in inputs(node) {
                if wanted.is_none() || wanted == shown(node) {
                    continue;
                }
                let running = desk.set_up();
                let mut b = Bench::open(&running, section);
                let before = b.shown(&node.id);
                b.edit(&(node.id.clone(), edit));
                if b.sent.is_empty()
                    || b.sent
                        .iter()
                        .any(|(c, r)| r.is_err() || leaves_the_process(c))
                    || b.shown(&node.id) == before
                {
                    continue;
                }
                assert!(b.window.can_undo(), "{} lacks undo: {:?}", k.id(), b.sent);
                b.input(WindowInput::Undo);
                b.settle();
                assert_eq!(b.shown(&node.id), before, "{} model: {:?}", k.id(), b.sent);
                drop(b);
                let reloaded = Bench::open(&running, section);
                assert_eq!(reloaded.shown(&node.id), before, "{} file", k.id());
                checked.insert(k.id().to_owned());
            }
        }
    }
    checked
}

/// Presses the restore button of the page and confirms; `false` when the page has nothing to restore.
fn press_restore(b: &mut Bench) -> bool {
    let named = |b: &Bench, end: &str| {
        b.tree()
            .nodes()
            .find(|n| n.enabled && n.id.to_string().ends_with(end))
            .map(|n| n.id.clone())
    };
    let Some(button) = named(b, "/restore-page") else {
        return false;
    };
    b.edit(&(button, Edit::Press));
    let confirm = named(b, "restore-page/confirm").expect("the window asks before it restores");
    b.edit(&(confirm, Edit::Press));
    true
}

/// The arrangement, and the layout the page shows for each workspace on each monitor.
type Layouts = (ArrangementChoice, BTreeMap<(u32, &'static str), LayoutId>);

fn layouts(b: &Bench) -> Layouts {
    let model = preferences_model(&b.app.borrow());
    let mut shown = BTreeMap::new();
    for row in &model.workspace_layout_rows {
        for monitor in ["A", "B"] {
            let own = model
                .workspace_output_layouts
                .iter()
                .find(|(workspace, name, _)| *workspace == row.workspace && name == monitor);
            let layout = own.map_or(row.layout, |(_, _, layout)| *layout);
            shown.insert((row.workspace, monitor), layout);
        }
    }
    (model.arrangement, shown)
}

/// Restores the page of the layouts, then takes the restore back: the layouts before, after the
/// restore and after the undo.
pub fn restore_layouts_and_undo(desk: Desk) -> [Layouts; 3] {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Layouts);
    let before = layouts(&b);
    assert!(press_restore(&mut b), "the page has something to restore");
    b.settle();
    let restored = layouts(&b);
    assert!(!press_restore(&mut b), "the page is restored: {:?}", b.sent);
    b.input(WindowInput::Undo);
    b.settle();
    [before, restored, layouts(&b)]
}

/// Restores the page of the layouts, turns one layout per monitor on again and goes to
/// `workspace`: the layouts the page shows before and after the monitors show that workspace.
pub fn layouts_per_monitor_after_a_restore(desk: Desk, workspace: u32) -> [Layouts; 2] {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Layouts);
    assert!(press_restore(&mut b), "the page has something to restore");
    b.settle();
    let per_monitor = PreferencesChange::SetArrangement(ArrangementChoice::IndependentPerOutput);
    b.input(WindowInput::Submit(per_monitor));
    b.settle();
    let shown = layouts(&b);
    let mut inventory = running.shared.inventory.lock().unwrap();
    inventory.as_mut().expect("the desk has windows").workspace = WorkspaceId::new(workspace);
    drop(inventory);
    b.settle();
    let model = preferences_model(&b.app.borrow());
    assert_eq!(model.active_workspace, workspace);
    [shown, layouts(&b)]
}

/// Picks a layout, then takes it back: the layouts before, after the pick and after the undo.
pub fn undo_a_layout(desk: Desk, pick: PreferencesChange) -> [Layouts; 3] {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Layouts);
    let before = layouts(&b);
    b.input(WindowInput::Submit(pick));
    b.settle();
    let picked = layouts(&b);
    b.input(WindowInput::Undo);
    b.settle();
    [before, picked, layouts(&b)]
}

/// A restored desktop must survive a session restart.
pub fn restore_desk(desk: Desk) {
    for &section in SectionId::all() {
        let running = desk.set_up();
        let mut b = Bench::open(&running, section);
        if !press_restore(&mut b) {
            continue;
        }
        b.settle();
        let engine = running.engine();
        let policy = Arc::clone(&b.app.borrow().state().policy);
        let sent = format!("{:?}", b.sent);
        drop(b);
        let restarted = desk.set_up();
        std::fs::copy(&running.config, &restarted.config).unwrap();
        let mut later = Bench::open(&restarted, section);
        later.settle();
        assert_eq!(engine.0, restarted.engine().0, "{section:?} {sent}");
        assert_eq!(engine.1, restarted.engine().1, "{section:?} {sent}");
        assert_eq!(
            policy,
            later.app.borrow().state().policy,
            "{section:?} {sent}"
        );
    }
}

/// Compare the open page, the saved file and a new session for a setting shortcut.
pub fn saved_action(desk: Desk, id: &str, control: ControlId) {
    let section = if control == ControlId::Tiling {
        SectionId::Application
    } else if control == ControlId::FocusFollowsMouse {
        SectionId::Mouse
    } else {
        SectionId::Layouts
    };
    let running = desk.set_up();
    let mut b = Bench::open(&running, section);
    let value = |b: &Bench| {
        let m = b.model();
        match control {
            ControlId::Tiling => m.tiling_enabled.to_string(),
            ControlId::FocusFollowsMouse => m.mouse.focus_follows_mouse.to_string(),
            ControlId::NewWindowsToMain => m.general.new_windows_to_main.to_string(),
            ControlId::MaxCount => m.general.window_max_count.to_string(),
            _ => panic!("{id}: unhandled setting"),
        }
    };
    let before = (b.saved(), value(&b));
    running
        .shared
        .events
        .lock()
        .unwrap()
        .push(tessera_backend::BackendEvent::ShortcutTriggered(
            tessera_backend::ShortcutAction::from_key(id).unwrap(),
        ));
    b.settle();
    b.input(WindowInput::ModelChanged);
    let after = value(&b);
    assert_ne!(after, before.1, "key {id}");
    assert_ne!(before.0, b.saved(), "file {id}");
    // The tiling switch lives in the window header, outside the page tree.
    let tree = if control == ControlId::Tiling {
        let model = b.model();
        tessera_ui::preferences::pages::shell::shell(
            |section| section.offered(&model),
            b.window.shown(),
            Some(model.tiling_enabled),
        )
    } else {
        b.tree()
    };
    assert!(
        tree.nodes().any(|node| {
            node.id.key("row") == Some(control.id()) && shown(node).as_ref() == Some(&after)
        }),
        "open page {id}: {after}"
    );
    drop(b);
    assert_eq!(
        value(&Bench::open(&running, section)),
        after,
        "restart {id}"
    );
}
