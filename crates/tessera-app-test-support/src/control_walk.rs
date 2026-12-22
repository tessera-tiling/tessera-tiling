// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives the Preferences window over a running session, one control at a time: the reader's
//! input goes through the window controller and the change callback of the running app, and the
//! effect is read back from the page, from the windows of the fake desktop, from the page opened
//! again and from a second session started on the saved file.
//!
//! [`walk`] finds the controls in the trees of the pages, so a control that is added to a page is
//! walked with no change here.

mod bench;
mod desk;
mod inputs;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::{ArrangementChoice, ChangeFailure, PreferencesChange};

use bench::{Bench, leaves_the_process};
pub use desk::Desk;
use inputs::{Step, inputs, shown};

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
    /// Each fault with the path of its control; `per monitor:` marks those that only the
    /// arrangement with one layout per monitor has.
    pub faults: BTreeSet<(String, Fault)>,
    /// Each setting the walk found a row for.
    pub settings: BTreeSet<&'static str>,
    /// Each control that sent a change, and whether one of its changes moved a window.
    moved: BTreeMap<String, bool>,
}

/// Walks every page of `desk`, in the shared arrangement and in the one per monitor.
pub fn walk(desk: Desk) -> Walk {
    std::thread::scope(|threads| {
        let pages: Vec<_> = SectionId::all()
            .iter()
            .map(|section| threads.spawn(|| walk_page(desk, *section)))
            .collect();
        let mut all = Walk::default();
        for page in pages {
            let page = page.join().expect("the page is walked");
            all.faults.extend(page.faults);
            all.settings.extend(page.settings);
        }
        all
    })
}

fn walk_page(desk: Desk, section: SectionId) -> Walk {
    let per_monitor = Desk {
        arrangement: ArrangementChoice::IndependentPerOutput,
        ..desk
    };
    let (mut shared, per_monitor) = std::thread::scope(|threads| {
        let other = threads.spawn(|| walk_arranged(per_monitor, section));
        (
            walk_arranged(desk, section),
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
    shared.settings.extend(per_monitor.settings);
    shared
}

/// The control `id` as the faults name it.
fn path(id: &NodeId) -> String {
    let id = id.to_string();
    id.rsplit_once("/content/")
        .map_or(id.clone(), |(_, under)| under.to_owned())
}

fn walk_arranged(desk: Desk, section: SectionId) -> Walk {
    let mut found = Walk::default();
    let mut walked = BTreeSet::new();
    // Each place is what the reader did to get there: a sheet opened, a row selected.
    let mut places: Vec<Vec<Step>> = vec![Vec::new()];
    while let Some(place) = places.pop() {
        let running = desk.set_up();
        let mut at_place = Bench::open(&running, section);
        place.iter().for_each(|step| at_place.edit(step));
        for node in at_place.tree().nodes() {
            let setting = node.id.key("row").and_then(ControlId::parse);
            found.settings.extend(setting.map(ControlId::id));
            if !node.enabled || !walked.insert(node.id.clone()) {
                continue;
            }
            for (edit, wanted) in inputs(node) {
                let step = (node.id.clone(), edit);
                let led_on = try_control(desk, section, &place, node, &step, wanted, &mut found);
                if led_on {
                    places.push([place.clone(), vec![step]].concat());
                }
            }
        }
    }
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
    let before = (bench.tree().clone(), bench.enabled(), running.frames());
    bench.sent.clear();
    bench.asked.clear();

    bench.edit(step);
    let redrawn = *bench.tree() != before.0;
    // The other arrangement has a walk of its own.
    let rearranged = matches!(
        bench.sent[..],
        [(PreferencesChange::SetArrangement(_), _), ..]
    );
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
        unsaved_fault(desk, section, place, step, &wanted, &bench).map(&mut fault);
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

    let mut later = Bench::open(&running, section);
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

/// What is wrong with the page after `step` when the file cannot be written: the control keeps the
/// value given, and the page offers the controls it offers once that value is `saved`.
fn unsaved_fault(
    desk: Desk,
    section: SectionId,
    place: &[Step],
    step: &Step,
    wanted: &Option<String>,
    saved: &Bench,
) -> Option<Fault> {
    let running = desk.set_up();
    let mut bench = Bench::open(&running, section);
    place.iter().for_each(|step| bench.edit(step));
    bench.settle();
    bench.sent.clear();
    crate::harness::block_saves(&running.config);
    bench.edit(step);
    let not_saved = |(_, answer): &(_, Result<(), ChangeFailure>)| {
        answer.as_ref().is_err_and(ChangeFailure::is_not_saved)
    };
    if !bench.sent.iter().any(not_saved) {
        return None;
    }
    if bench.shown(&step.0) != *wanted {
        return Some(Fault::NotKept);
    }
    (controls(&bench) != controls(saved)).then_some(Fault::DependentsBehind)
}

/// The controls of the page the reader can act on, without the row that tells the failed save.
fn controls(bench: &Bench) -> BTreeSet<NodeId> {
    let nodes = bench.tree().nodes();
    nodes
        .filter(|node| node.enabled && !inputs(node).is_empty())
        .filter(|node| node.id.key("row") != Some("save-failed"))
        .map(|node| node.id.clone())
        .collect()
}
