// SPDX-License-Identifier: GPL-3.0-or-later
//! The page of a change that the file could not take.
use super::*;

/// What is wrong with the page after `step` when the file cannot be written: the control keeps the
/// value given, and the page offers the controls it offers once that value is `saved`.
pub(super) fn unsaved_faults(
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
    if bench.window.notices().band().is_none() {
        fault(Fault::RefusedInSilence);
    }
    if bench.shown(&step.0) != *wanted {
        fault(Fault::NotKept);
    }
    let mut offered = controls(saved);
    if step.0.key("row") == Some(ControlId::UiStyle.id()) {
        // A restart takes the look from the file, so the page offers it only for a saved look.
        offered.retain(|id| id.key("row") != Some(ControlId::UiStyleRelaunch.id()));
    }
    let mut kept = controls(&bench);
    // Compare settings at the same point in the edit. Only the blocked write
    // offers diagnostic recovery, and the Rules undo expires independently.
    for page in [&mut offered, &mut kept] {
        page.retain(|id| {
            !matches!(
                (section, id.key("row"), id.key("toast")),
                (SectionId::About, Some("save-failed"), _) | (SectionId::Rules, _, Some("removed"))
            )
        });
    }
    if step.0.key("row") == Some(ControlId::NotifyNewVersion.id()) {
        // The switch starts a check, and its button waits for the answer of another thread.
        for page in [&mut offered, &mut kept] {
            page.retain(|id| id.key("row") != Some(ControlId::CheckNewVersion.id()));
        }
    }
    if kept != offered {
        eprintln!(
            "{}: missing {:?}, not expected {:?}",
            step.0,
            offered.difference(&kept).collect::<Vec<_>>(),
            kept.difference(&offered).collect::<Vec<_>>()
        );
        fault(Fault::DependentsBehind);
    }
}

/// The controls of the page the reader can act on, without the band that tells the failed save, the
/// restore, which changes what the file holds, and the undo of a toast, which a save replaces.
fn controls(bench: &Bench) -> BTreeSet<NodeId> {
    // Compare page dependents before the host adds its retry band and
    // restore footer. Those describe different persistence outcomes.
    let page = bench.window.page().expect("open page");
    let tree = bench
        .window
        .question()
        .or_else(|| page.dialog())
        .unwrap_or_else(|| page.tree());
    tree.nodes()
        .filter(|node| node.enabled && !inputs(node).is_empty())
        .map(|node| node.id.clone())
        .collect()
}
