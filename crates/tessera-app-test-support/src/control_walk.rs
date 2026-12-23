// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives the Preferences window over a running session, one control at a time: the reader's
//! input goes through the window controller and the change callback of the running app, and the
//! effect is read back from the page, from the windows of the fake desktop, from the page opened
//! again and from a second session started on the saved file.
//!
//! [`walk`] finds the controls in the trees of the pages, so a control that is added to a page is
//! walked with no change here.

pub mod actions;
mod bench;
mod desk;
mod inputs;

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
pub use inputs::inputs;
use inputs::{Step, shown};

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
        let approval = walk_arranged(
            Desk {
                approval_required: true,
                ..desk
            },
            SectionId::Application,
        );
        all.settings.extend(approval.settings);
        all.faults.extend(approval.faults);
        let running = desk.set_up();
        let mut header = Bench::open(&running, SectionId::About);
        let enabled = |b: &Bench| preferences_model(&b.app.borrow()).tiling_enabled;
        let wanted = !enabled(&header);
        let id = NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
            .child("window")
            .child("header")
            .keyed("row", ControlId::Tiling.id());
        header.edit(&(id.clone(), Edit::Toggle(wanted)));
        header.settle();
        all.settings.insert(ControlId::Tiling.id());
        if enabled(&header) != wanted {
            all.faults.insert((path(&id), Fault::Dead));
        }
        drop(header);
        if enabled(&Bench::open(&running, SectionId::About)) != wanted {
            all.faults.insert((path(&id), Fault::NotSaved));
        }
        all
    })
}

pub fn walk_page(desk: Desk, section: SectionId) -> Walk {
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
        // Native entry peers keep their own text. Replay the draft before pressing
        // its action, whose submitted value is checked by the page scenario.
        let mut place = place;
        if matches!(section, SectionId::Contributed(_)) {
            for node in at_place
                .tree()
                .nodes()
                .filter(|n| n.enabled && n.kind == NodeKind::TextField)
            {
                let text = if shown(node).as_deref() == Some("org.example.New") {
                    "renamed"
                } else {
                    "org.example.New"
                };
                let step = (node.id.clone(), Edit::Text(text.into()));
                at_place.edit(&step);
                walked.insert(node.id.clone());
                place.push(step);
            }
        }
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
        unsaved_faults(desk, section, place, step, &wanted, &bench, &mut fault);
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

/// What is wrong with the page after `step` when the file cannot be written: the control keeps the
/// value given, and the page offers the controls it offers once that value is `saved`.
fn unsaved_faults(
    desk: Desk,
    section: SectionId,
    place: &[Step],
    step: &Step,
    wanted: &Option<String>,
    saved: &Bench,
    fault: &mut impl FnMut(Fault),
) {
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
        return;
    }
    if bench.shown(&step.0) != *wanted {
        fault(Fault::NotKept);
    }
    if controls(&bench) != controls(saved) {
        fault(Fault::DependentsBehind);
    }
}

/// The controls of the page the reader can act on, without the band that tells the failed save, the
/// restore, which changes what the file holds, and the undo of a toast, which a save replaces.
fn controls(bench: &Bench) -> BTreeSet<NodeId> {
    let tree = bench.tree();
    tree.nodes()
        .filter(|node| node.enabled && !inputs(node).is_empty())
        .filter(|node| node.id.key("row") != Some("save-failed"))
        .filter(|node| node.id.key("banner") != Some("save-failed"))
        .filter(|node| node.id.name() != Some("restore-page"))
        .filter(|node| !node.id.to_string().contains("/toast:"))
        .map(|node| node.id.clone())
        .collect()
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

/// An editor can change the file before the session has received its reload.
pub fn undo_preserves_unread_edit(desk: Desk) {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Mouse);
    let edit = PreferencesChange::SetFocusFollowsMouse(true);
    b.input(WindowInput::Submit(edit));
    b.settle();
    assert!(b.window.can_undo());
    let external = "focus-follows-mouse: false\n# edited after the window saved\n";
    std::fs::write(&running.config, external).unwrap();
    b.sent.clear();
    b.input(WindowInput::Undo);
    assert!(b.sent.is_empty());
    assert_eq!(std::fs::read_to_string(&running.config).unwrap(), external);
}

/// While the file is broken no control writes a setting, each control that the broken file turns
/// off says why, and the report can still be copied.
#[test]
fn broken_configuration_walk() {
    let platform = tessera_ui::Platform::MacOs;
    let healthy = Desk::public("", platform);
    let broken = Desk::public("window-max-count: ]", platform);
    let mut turned_off = 0;
    for &section in SectionId::all() {
        let usable = Bench::open(&healthy.set_up(), section).enabled();
        let running = broken.set_up();
        let start = Bench::open(&running, section);
        for node in start.tree().nodes() {
            if !node.enabled {
                if usable.contains(&node.id) {
                    turned_off += 1;
                    assert!(node.disabled_reason.is_some(), "{} says no reason", node.id);
                }
                continue;
            }
            for (edit, _) in inputs(node) {
                let mut bench = Bench::open(&running, section);
                bench.sent.clear();
                bench.edit(&(node.id.clone(), edit));
                for (change, _) in bench.sent {
                    assert!(!change.writes_preference(), "{} sent {change:?}", node.id);
                }
            }
        }
    }
    assert!(turned_off > 20, "{turned_off}");

    let running = broken.set_up();
    let mut about = Bench::open(&running, SectionId::About);
    let copy = about
        .tree()
        .nodes()
        .find(|node| {
            node.anchor.as_deref() == Some(tessera_ui::preferences::pages::about::DEBUG_COPY)
        })
        .expect("the page has the button of the report")
        .clone();
    assert!(copy.enabled);
    about.asked.clear();
    about.edit(&(copy.id, Edit::Press));
    assert!(!about.asked.is_empty(), "the window copies the report");
}

/// The button of a problem notice leads to the page with the title of "Issues" in focus.
#[test]
fn the_button_of_a_problem_notice_opens_the_issues() {
    use tessera_app::wiring::{Input, Reply};
    use tessera_ui::preferences::window_controller::WindowCommand;
    let running = Desk::public("not-a-setting: 1", tessera_ui::Platform::Linux).set_up();
    let mut bench = Bench::open(&running, SectionId::Mouse);
    let started = bench.app.borrow_mut().handle(Input::Start).result;
    started.expect("the session starts");
    bench.clock.advance(std::time::Duration::from_secs(3));
    let told = bench.app.borrow_mut().handle(Input::Tick).feedback;
    let notice = told.iter().find(|notice| notice.unasked);
    let (button, _) = notice
        .and_then(|notice| notice.actions.clone())
        .expect("a button");
    let reply = bench
        .app
        .borrow_mut()
        .handle(Input::Tray(button.action))
        .result;
    let Ok(Reply::OpenPage(section)) = reply else {
        panic!("the button opens a page, not {reply:?}");
    };
    let mut commands: Vec<WindowCommand> = Vec::new();
    let page = Some(section.id().to_owned());
    bench
        .window
        .handle(WindowInput::Open { page }, &mut commands);
    assert_eq!(bench.window.shown(), SectionId::About);
    let Some(WindowCommand::Focus(issues)) = commands.last() else {
        panic!("the page takes the focus: {commands:?}");
    };
    let title = bench.tree().get(&issues.child("heading"));
    let title = title.expect("the focused group starts with its title");
    let english = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(title.text.as_ref().unwrap().resolve(&english), "Issues");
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
    if control != ControlId::Tiling {
        assert!(b.tree().nodes().any(|n|n.id.key("row")==Some(control.id()) && shown(n).as_ref()==Some(&after)),"open page {id}: {after}");
    }
    drop(b);
    assert_eq!(
        value(&Bench::open(&running, section)),
        after,
        "restart {id}"
    );
}
