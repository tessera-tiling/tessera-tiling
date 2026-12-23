// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout memory across workspace switches.
//!
//! `PerWorkspace` (the default) stashes the selected layouts of the workspace
//! being left and restores the target's; `Global` keeps the current ones.
//! Switching the policy never changes the current layout.

use std::collections::BTreeMap;

use tessera_core::LayoutMemory;
use tessera_core::commands::{Command, Effect, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_core::model::{
    ArrangementMode, LayoutChoice, OutputId, Session, SlotLayout, TopologyProfile, WorkspaceId,
};

const A: OutputId = OutputId::new(0);
const B: OutputId = OutputId::new(1);

/// Two outputs and three workspaces, starting on workspace 0 with `Tall`.
fn state() -> Session {
    let mut state = Session::default();
    state.set_work_area(A, Rect::new(0, 0, 1000, 800).unwrap());
    state.set_work_area(B, Rect::new(1000, 0, 1000, 800).unwrap());
    crate::model::commands_support::set_workspaces(&mut state, 3);
    state
}

fn run(state: &mut Session, command: Command) -> Vec<Effect> {
    apply_command(state, command).unwrap().effects
}

fn select_workspace(state: &mut Session, workspace: u32) {
    crate::model::commands_support::apply_and_confirm(
        state,
        Command::SelectWorkspace(WorkspaceId::new(workspace)),
    )
    .unwrap();
}

/// Everything a per-workspace switch stashes and restores.
fn selected(state: &Session) -> (LayoutId, LayoutOptions, BTreeMap<OutputId, SlotLayout>) {
    let shared = state.effective(None);
    let per_output = state
        .ordered_outputs()
        .into_iter()
        .filter_map(|output| {
            Some((
                output,
                state
                    .layouts()
                    .get(&state.layout_slot(Some(output)))?
                    .clone(),
            ))
        })
        .collect();
    (shared.layout(), shared.options, per_output)
}

#[test]
fn global_memory_keeps_the_layout_across_workspace_switches() {
    let mut state = state();
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);

    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);

    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
}

#[test]
fn per_workspace_memory_restores_each_workspace_layout() {
    let mut state = state();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);

    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);

    select_workspace(&mut state, 1);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
}

/// The memory leaves `per_output_layouts` and the options (ratio, count) inside the
/// stash that only `PerWorkspace` swaps, so `Global` keeps all of them.
#[test]
fn global_memory_keeps_the_options_and_output_layouts_across_switches() {
    let mut state = state();
    // Workspace 1 remembers the defaults before the memory turns off.
    select_workspace(&mut state, 1);
    select_workspace(&mut state, 0);
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));

    run(&mut state, Command::SetMainPaneRatio(0.7));
    run(&mut state, Command::IncreaseMainPaneCount);
    run(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    );
    state.focus_choice = Some(B);
    run(&mut state, Command::SelectLayout(LayoutId::Column));
    run(&mut state, Command::IncreaseMainPaneCount);
    let current = selected(&state);
    assert!((current.1.main_pane_ratio - 0.7).abs() < 1e-9);
    assert_eq!(current.1.main_pane_count, 2);
    assert_eq!(current.2[&B].layout(), LayoutId::Column);
    assert_eq!(current.2[&B].options.main_pane_count, 3);

    for workspace in [1, 2, 0] {
        select_workspace(&mut state, workspace);
        assert_eq!(selected(&state), current, "workspace {workspace}");
    }
}

#[test]
fn turning_per_workspace_on_keeps_the_current_layout() {
    let mut state = state();
    // Workspace 0 remembers `Tall` while the memory is per workspace.
    select_workspace(&mut state, 1);
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);

    let effects = run(
        &mut state,
        Command::SetLayoutMemory(LayoutMemory::PerWorkspace),
    );

    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.policy.layout_memory, LayoutMemory::PerWorkspace);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    // The kept layout is what workspace 0 remembers from now on.
    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Column));
    select_workspace(&mut state, 0);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    select_workspace(&mut state, 1);
    assert_eq!(state.effective(None).layout(), LayoutId::Column);
}

#[test]
fn turning_per_workspace_off_promotes_the_current_layout_to_global() {
    let mut state = state();
    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    select_workspace(&mut state, 1);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);

    let effects = run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));

    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.policy.layout_memory, LayoutMemory::Global);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    for workspace in [0, 2, 1] {
        select_workspace(&mut state, workspace);
        assert_eq!(
            state.effective(None).layout(),
            LayoutId::Wide,
            "workspace {workspace}"
        );
    }
}

fn ratio(state: &Session) -> f64 {
    state.effective(None).options.main_pane_ratio
}

/// The options each layout remembers (`Session::layouts`, read by
/// `switch_layout`) obey the same policy: under `Global` their key ignores the
/// workspace, so a layout keeps its ratio on every workspace, and a write made
/// on one workspace is what the next one reads.
#[test]
fn global_memory_shares_the_per_layout_options_across_workspaces() {
    let mut state = state();
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));

    run(&mut state, Command::SetMainPaneRatio(0.7));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    assert!((ratio(&state) - 0.7).abs() < 1e-9, "{}", ratio(&state));

    // Leaving `Tall` on workspace 1 writes the shared slot, and workspace 0
    // reads it back instead of keeping the 0.7 it wrote before.
    run(&mut state, Command::SetMainPaneRatio(0.6));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    assert!((ratio(&state) - 0.6).abs() < 1e-9, "{}", ratio(&state));
}

/// Entering `Global` carries the current workspace's per-layout options into
/// the shared memory (the current workspace layout becomes the global one): a ratio set
/// before the switch is not reset to the default the first time the layout is
/// selected again.
#[test]
fn entering_global_carries_the_per_layout_options_of_the_current_workspace() {
    let mut state = state();
    run(&mut state, Command::SetMainPaneRatio(0.7));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    // Another workspace's knobs must not leak into the shared memory.
    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    run(&mut state, Command::SetMainPaneRatio(0.6));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);

    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));
    run(&mut state, Command::SelectLayout(LayoutId::Tall));

    assert!((ratio(&state) - 0.7).abs() < 1e-9, "{}", ratio(&state));
}

/// The same script under `PerWorkspace` keeps one memory per workspace: a
/// layout never visited on workspace 1 starts at the default there, and
/// workspace 0 still has its own ratio.
#[test]
fn per_workspace_memory_keeps_the_per_layout_options_per_workspace() {
    let mut state = state();

    run(&mut state, Command::SetMainPaneRatio(0.7));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 1);
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    assert!((ratio(&state) - 0.5).abs() < 1e-9, "{}", ratio(&state));

    run(&mut state, Command::SetMainPaneRatio(0.6));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    select_workspace(&mut state, 0);
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    assert!((ratio(&state) - 0.7).abs() < 1e-9, "{}", ratio(&state));
}

/// The shared slots and the per-workspace ones never write into each other:
/// what a workspace remembered before the memory turned global is back, as it
/// was, when the memory turns per workspace again.
#[test]
fn the_global_options_memory_leaves_the_per_workspace_one_alone() {
    let mut state = state();
    run(&mut state, Command::SetMainPaneRatio(0.7));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));

    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    run(&mut state, Command::SetMainPaneRatio(0.6));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));

    run(
        &mut state,
        Command::SetLayoutMemory(LayoutMemory::PerWorkspace),
    );
    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    assert!((ratio(&state) - 0.7).abs() < 1e-9, "{}", ratio(&state));
}

/// Only entering `Global` carries the current workspace's per-layout options
/// into the shared memory. Setting `Global` again while it is already global
/// (a reload, the preference saved twice) must not overwrite the shared
/// options with the ones the workspace remembered before the memory turned
/// global.
#[test]
fn reapplying_global_keeps_the_global_options() {
    let mut state = state();
    run(&mut state, Command::SetMainPaneRatio(0.7));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));

    run(&mut state, Command::SelectLayout(LayoutId::Tall));
    assert!((ratio(&state) - 0.7).abs() < 1e-9, "{}", ratio(&state));
    run(&mut state, Command::SetMainPaneRatio(0.3));
    run(&mut state, Command::SelectLayout(LayoutId::Wide));

    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));
    run(&mut state, Command::SelectLayout(LayoutId::Tall));

    assert!((ratio(&state) - 0.3).abs() < 1e-9, "{}", ratio(&state));
}

/// Under `Global` there is no layout of a workspace to remember:
/// choosing one for another workspace changes nothing, and nothing of it
/// comes back when the memory turns per workspace again.
#[test]
fn under_global_a_choice_for_another_workspace_is_not_remembered() {
    let mut state = state();
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));
    let before = state.clone();

    let effects = run(
        &mut state,
        Command::SetWorkspaceLayout {
            workspace: WorkspaceId::new(1),
            layout: LayoutId::Wide,
        },
    );

    assert!(effects.is_empty(), "{effects:?}");
    assert_eq!(state, before);
    assert_eq!(state.workspace_layout(WorkspaceId::new(1)), None);
    run(
        &mut state,
        Command::SetLayoutMemory(LayoutMemory::PerWorkspace),
    );
    select_workspace(&mut state, 1);
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
}

/// Under `Global` a choice for the current workspace sets the one layout on
/// screen, for every workspace, without writing a per-workspace entry.
#[test]
fn under_global_a_choice_for_the_current_workspace_sets_the_global_layout() {
    let mut state = state();
    run(&mut state, Command::SetLayoutMemory(LayoutMemory::Global));

    let effects = run(
        &mut state,
        Command::SetWorkspaceLayout {
            workspace: WorkspaceId::new(0),
            layout: LayoutId::Wide,
        },
    );

    assert!(!effects.is_empty());
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    assert_eq!(state.workspace_layout(WorkspaceId::new(0)), None);
    select_workspace(&mut state, 2);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
}

/// Under `PerWorkspace` the choice is what the workspace remembers.
#[test]
fn per_workspace_memory_remembers_a_workspace_layout_choice() {
    let mut state = state();

    run(
        &mut state,
        Command::SetWorkspaceLayout {
            workspace: WorkspaceId::new(1),
            layout: LayoutId::Wide,
        },
    );

    assert_eq!(
        state
            .workspace_layout(WorkspaceId::new(1))
            .map(|saved| saved.shared.layout),
        Some(LayoutId::Wide)
    );
    select_workspace(&mut state, 1);
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
}

/// An independent monitor layout retiles only that output.
#[test]
fn a_monitor_layout_on_the_active_workspace_is_independent_and_retiles_it() {
    let mut state = state();

    run(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    );
    let effects = run(
        &mut state,
        Command::SetWorkspaceOutputLayout {
            workspace: WorkspaceId::new(0),
            output: B,
            layout: LayoutId::Wide,
        },
    );

    assert_eq!(effects, vec![Effect::Retile { output: B }]);
    assert_eq!(
        state.policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(B))].layout(),
        LayoutId::Wide
    );
    assert_ne!(
        state
            .layouts()
            .get(&state.layout_slot(Some(A)))
            .map(|s| s.layout()),
        Some(LayoutId::Wide)
    );
}

/// A built-in layout picked for a monitor ends its custom layout, on the workspace shown and on
/// another one. The other monitor keeps its own.
#[test]
fn a_built_in_layout_picked_for_a_monitor_ends_its_custom_layout() {
    for shown in [0, 1] {
        let mut state = state();
        run(
            &mut state,
            Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        );
        let custom = LayoutChoice::Custom("spiral".to_owned());
        state.set_layout_choice(Some(A), custom.clone());
        state.set_layout_choice(Some(B), custom.clone());
        let slots = [A, B].map(|output| state.layout_slot(Some(output)));
        select_workspace(&mut state, shown);

        let effects = run(
            &mut state,
            Command::SetWorkspaceOutputLayout {
                workspace: WorkspaceId::new(0),
                output: B,
                layout: LayoutId::Grid,
            },
        );

        if shown == 0 {
            assert_eq!(effects, vec![Effect::Retile { output: B }]);
        }
        let [a, b] = slots.map(|slot| state.layouts()[&slot].clone());
        assert_eq!(
            (b.layout(), b.choice()),
            (LayoutId::Grid, LayoutChoice::Native)
        );
        assert_eq!(
            a.choice(),
            custom,
            "the other monitor keeps its custom layout"
        );
    }
}

/// The same for the layout of a whole workspace that every monitor shares.
#[test]
fn a_built_in_layout_picked_for_a_workspace_ends_its_custom_layout() {
    for shown in [0, 1] {
        let mut state = state();
        let slot = state.layout_slot(None);
        state.set_layout_choice(None, LayoutChoice::Custom("spiral".to_owned()));
        select_workspace(&mut state, shown);

        run(
            &mut state,
            Command::SetWorkspaceLayout {
                workspace: WorkspaceId::new(0),
                layout: LayoutId::Grid,
            },
        );

        let entry = &state.layouts()[&slot];
        assert_eq!(
            (entry.layout(), &entry.choice()),
            (LayoutId::Grid, &LayoutChoice::Native)
        );
    }
}

/// Restoring a slot puts the entry back without effects.
#[test]
fn restoring_a_slot_writes_the_entry_and_retiles_only_on_change() {
    let mut state = state();
    let slot = state.layout_slot(None);
    let entry = tessera_core::model::SlotLayout::new(LayoutId::Grid, None, Default::default());

    let effects = run(
        &mut state,
        Command::RestoreSlot {
            workspace: slot.workspace,
            output: slot.output,
            entry: entry.clone(),
        },
    );
    assert!(!effects.is_empty());
    assert_eq!(state.layouts()[&slot], entry);
    let again = run(
        &mut state,
        Command::RestoreSlot {
            workspace: slot.workspace,
            output: slot.output,
            entry: entry.clone(),
        },
    );
    assert!(again.is_empty());

    let options = LayoutOptions {
        main_pane_count: 2,
        ..LayoutOptions::default()
    };
    let effects = run(
        &mut state,
        Command::RestoreSlotOptions {
            workspace: slot.workspace,
            output: slot.output,
            options,
        },
    );
    assert!(effects.is_empty());
    assert_eq!(state.layouts()[&slot].options, options);
    assert_eq!(state.layouts()[&slot].layout(), LayoutId::Grid);
}

/// Shows the layout of a profile on `output`, over what the user has there.
fn show_profile_layout(state: &mut Session, output: OutputId, layout: LayoutId) {
    let slot = state.layout_slot(Some(output));
    let entry = state.slot_mut(Some(output)).clone();
    let entry = entry.with_profile_layout(layout);
    state.store_layout(slot.workspace, slot.output, entry);
}

/// Each output with its own layout; the user has `Wide` with a large main pane on `A`.
fn independent_with_wide_on_a() -> Session {
    let mut state = state();
    run(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    );
    state.set_output_layout(A, LayoutId::Wide);
    let options = LayoutOptions {
        main_pane_ratio: 0.7,
        ..LayoutOptions::default()
    };
    state.set_output_options(A, options);
    state
}

#[test]
fn the_layout_of_a_profile_is_shown_and_never_stored() {
    let mut state = independent_with_wide_on_a();
    let before = state.layouts().clone();
    let slot = state.layout_slot(Some(A));

    show_profile_layout(&mut state, A, LayoutId::Column);
    show_profile_layout(&mut state, A, LayoutId::Grid);
    let shown = state.effective(Some(A));
    assert_eq!(shown.layout(), LayoutId::Grid);
    assert_eq!(shown.options.main_pane_ratio, 0.5);
    assert_eq!(
        state.stored_layout(slot.workspace, slot.output),
        Some(&before[&slot])
    );

    state.end_profile_layouts();
    assert_eq!(state.layouts(), &before);
}

#[test]
fn a_pick_over_the_layout_of_a_profile_belongs_to_the_user() {
    let mut state = independent_with_wide_on_a();
    show_profile_layout(&mut state, A, LayoutId::Column);
    let on_a = |command| Command::OnOutput {
        output: A,
        command: Box::new(command),
    };

    run(&mut state, on_a(Command::SelectLayout(LayoutId::Row)));
    let chosen = state.end_profile_layouts();
    show_profile_layout(&mut state, A, LayoutId::Column);
    state.keep_over_profile(&chosen);
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Row);
    show_profile_layout(&mut state, A, LayoutId::Column);
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Row);
    state.end_profile_layouts();
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Row);
    show_profile_layout(&mut state, A, LayoutId::Grid);
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Grid);
    state.end_profile_layouts();

    run(&mut state, on_a(Command::SelectLayout(LayoutId::Wide)));
    assert_eq!(state.effective(Some(A)).options.main_pane_ratio, 0.7);
}

#[test]
fn reload_keeps_the_pick_but_reads_its_layout_and_size_from_the_new_entry() {
    let mut state = independent_with_wide_on_a();
    show_profile_layout(&mut state, A, LayoutId::Column);
    state.slot_mut(Some(A)).pick(LayoutId::Tall);
    let chosen = state.end_profile_layouts();
    state.set_output_layout(A, LayoutId::Row);
    state.set_output_options(
        A,
        LayoutOptions {
            main_pane_ratio: 0.63,
            ..LayoutOptions::default()
        },
    );
    show_profile_layout(&mut state, A, LayoutId::Column);
    state.keep_over_profile(&chosen);
    show_profile_layout(&mut state, A, LayoutId::Column);
    let entry = state.effective(Some(A));
    assert_eq!(entry.layout(), LayoutId::Row);
    assert_eq!(entry.options.main_pane_ratio, 0.63);
}

#[test]
fn a_script_over_the_layout_of_a_profile_falls_back_to_the_layout_of_the_user() {
    let mut state = independent_with_wide_on_a();
    show_profile_layout(&mut state, A, LayoutId::Column);

    state.set_layout_choice(Some(A), LayoutChoice::Native);
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Column);
    state.set_layout_choice(Some(A), LayoutChoice::Custom("mine".to_owned()));
    let entry = state.effective(Some(A));
    assert!(!entry.shows_profile_layout());
    assert_eq!(entry.layout(), LayoutId::Wide);

    // Until the profile switches the choice wins.
    show_profile_layout(&mut state, A, LayoutId::Column);
    assert_eq!(state.custom_layout_key(Some(A)), Some("mine"));
    state.end_profile_layouts();
    show_profile_layout(&mut state, A, LayoutId::Column);
    assert_eq!(state.custom_layout_key(Some(A)), None);
    state.forget_custom_layout("mine");
    state.end_profile_layouts();
    assert_eq!(state.custom_layout_key(Some(A)), None);
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Wide);
}

#[test]
fn a_new_workspace_shows_the_layout_of_a_profile_over_its_own() {
    let mut state = independent_with_wide_on_a();
    state.store_layout(
        Some(WorkspaceId::new(1)),
        None,
        SlotLayout::new(LayoutId::Row, None, LayoutOptions::default()),
    );
    show_profile_layout(&mut state, A, LayoutId::Column);

    select_workspace(&mut state, 1);
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Column);
    assert_eq!(state.effective(Some(B)).layout(), LayoutId::Row);
    state.end_profile_layouts();
    assert_eq!(state.effective(Some(A)).layout(), LayoutId::Row);
}

/// A context profile shows its layout with the standard size. The set of monitors remembers the
/// size of the user, on the active workspace and on the others.
#[test]
fn a_set_of_monitors_remembers_the_sizes_of_the_user_under_a_profile() {
    let mut state = state();
    for (workspace, main_pane_ratio) in [(0, 0.7), (1, 0.6)] {
        let options = LayoutOptions {
            main_pane_ratio,
            ..LayoutOptions::default()
        };
        let entry = SlotLayout::new(LayoutId::Tall, None, options);
        state.store_layout(
            Some(WorkspaceId::new(workspace)),
            None,
            entry.with_profile_layout(LayoutId::Wide),
        );
    }
    let set = TopologyProfile::capture(&state, 8);
    assert_eq!(set.main_pane_ratio, Some(0.7));
    assert_eq!(
        set.workspace_ratios,
        BTreeMap::from([(WorkspaceId::new(1), 0.6)])
    );
}
