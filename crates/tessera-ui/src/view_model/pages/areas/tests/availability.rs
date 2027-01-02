// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::*;
use crate::preferences::*;

#[test]
fn destination_exposes_backend_reason() {
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    assert_eq!(destination_unavailable(&model), None);
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    assert_eq!(destination_unavailable(&model), Some("Cannot move"));
}

#[test]
fn monitors_replace_areas_only_when_areas_are_unavailable() {
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.monitor_move_targets = vec![(1, "Left".into()), (2, "Right".into())];
    assert_eq!(monitor_alternative(&model), None);
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    assert_eq!(monitor_alternative(&model).map(<[_]>::len), Some(2));
    model.monitor_move_targets.clear();
    assert_eq!(monitor_alternative(&model), None);
}

fn window(id: u64, area: u32, output: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: "app".into(),
        instance: String::new(),
        title: None,
        placement: Some(WindowPlacement {
            output: Some(output),
            state: crate::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(id), area)
        }),
        workspace: Some(area),
    }
}

/// Without a window move the monitors are still the cards, to look at: nothing is offered
/// as a destination. With one, they are the destinations as before.
#[test]
fn monitors_without_a_window_move_are_cards_with_no_destination() {
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.monitors = vec![(1, "Left".into()), (2, "Right".into())];
    let rows = [window(1, 0, 1)];
    let mut state = AreasState::new(vec![(0, "One".into())], &rows, 0);
    state.use_monitors_of(&model);
    assert!(
        !state.moves_to_monitors(),
        "areas work: the cards are areas"
    );
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    state.use_monitors_of(&model);
    assert!(state.moves_to_monitors());
    assert!(state.monitors_view_only());
    assert_eq!(state.board().len(), 2);
    assert_eq!(state.destination_name(2), Some("Right"));
    state.set_filter(AreaFilter::Area(1));
    assert!(state.destinations().is_empty());
    assert_eq!(state.groups()[0].windows.len(), 1);
    assert_eq!(monitor_alternative(&model), None);
    model.monitor_move_targets = model.monitors.clone();
    state.use_monitors_of(&model);
    assert!(!state.monitors_view_only());
    assert_eq!(state.destinations(), [(2, "Right".to_owned())]);
}

#[test]
fn monitor_move_skips_windows_already_there_and_keeps_areas_and_undo() {
    let rows = [window(1, 0, 1), window(2, 0, 2)];
    let mut state = AreasState::new(vec![(0, "One".into())], &rows, 0);
    state.use_monitors(vec![(1, "Left".into()), (2, "Right".into())]);
    state.toggle(tessera_core::layout::WindowId::new(1));
    state.toggle(tessera_core::layout::WindowId::new(2));
    state.set_destination(Some(2));
    let plan = state.plan_move();
    assert_eq!(
        plan,
        vec![MoveStep {
            window: tessera_core::layout::WindowId::new(1),
            from: 1,
            to: 2
        }]
    );
    let outcome = state.record_move(&plan, &[]);
    assert_eq!(
        (outcome.moved, outcome.failed, outcome.destination),
        (1, 0, 2)
    );
    assert!(state.has_undo());
    assert_eq!(state.destination_name(2), Some("Right"));
    assert!(
        state.plan_move().is_empty(),
        "both windows sit on Right now"
    );
    assert_eq!(
        state.take_undo(),
        Some(vec![MoveStep {
            window: tessera_core::layout::WindowId::new(1),
            from: 2,
            to: 1
        }]),
        "the window goes back to the monitor it left"
    );
}

#[test]
fn a_monitor_move_of_a_window_with_no_known_monitor_offers_no_undo() {
    let mut unplaced = window(1, 0, 1);
    if let Some(placement) = unplaced.placement.as_mut() {
        placement.output = None;
    }
    let mut state = AreasState::new(vec![(0, "One".into())], &[unplaced], 0);
    state.use_monitors(vec![(1, "Left".into()), (2, "Right".into())]);
    let plan = state.plan_move_one(tessera_core::layout::WindowId::new(1), 2);
    assert_eq!(plan.len(), 1);
    assert_eq!(state.record_move(&plan, &[]).moved, 1);
    assert!(!state.has_undo(), "no previous monitor to return to");
}

#[test]
fn cards_on_counts_only_the_windows_of_one_monitor() {
    let model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    let rows = [window(1, 0, 1), window(2, 0, 2), window(3, 0, 2)];
    let state = AreasState::new(vec![(0, "One".into())], &rows, 0);
    let counts = |output| {
        let cards = state.cards_on(&model, output);
        cards[0].tiled + cards[0].floating
    };
    assert_eq!(counts(None), 3);
    assert_eq!(counts(Some(1)), 1);
    assert_eq!(counts(Some(2)), 2);
    assert_eq!(state.cards(&model)[0].tiled, 3);
}

/// The layout that an area has of its own is not the one that its monitors show, when each of them
/// has another one.
#[test]
fn a_card_names_the_layout_in_force_on_the_monitor() {
    use tessera_core::layout::LayoutId::{Column, Tall, Wide};
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = [(0, "One"), (1, "Two")]
        .map(|(workspace, name)| WorkspaceLayoutRow {
            workspace,
            name: name.into(),
            layout: Tall,
        })
        .to_vec();
    model.monitors = vec![(1, "Left".into()), (2, "Right".into())];
    model.focused_output = Some(1);
    model.workspace_output_layouts = vec![
        (0, "Left".into(), Wide),
        (0, "Right".into(), Column),
        (1, "Left".into(), Wide),
    ];
    let state = AreasState::new(vec![(0, "One".into()), (1, "Two".into())], &[], 0);
    let layouts = |model: &PreferencesModel, output| {
        let cards = state.cards_on(model, output);
        [cards[0].layout, cards[1].layout]
    };
    // The entries of the other area wait while all monitors share one layout.
    assert_eq!(layouts(&model, None), [Wide, Tall]);
    assert_eq!(layouts(&model, Some(2)), [Column, Tall]);
    model.arrangement = ArrangementChoice::IndependentPerOutput;
    assert_eq!(layouts(&model, None), [Wide, Wide]);
    assert_eq!(layouts(&model, Some(2)), [Column, Tall]);
}

#[test]
fn clearing_the_selection_is_one_operation() {
    let rows = [window(1, 0, 1), window(2, 0, 1), window(3, 0, 1)];
    let mut state = AreasState::new(vec![(0, "One".into())], &rows, 0);
    state.toggle(tessera_core::layout::WindowId::new(1));
    state.toggle(tessera_core::layout::WindowId::new(3));
    assert_eq!(state.selected_count(), 2);

    state.clear_selection();

    assert_eq!(state.selected_count(), 0);
    assert!(!state.has_selection());
    assert!(
        !state.is_selected(tessera_core::layout::WindowId::new(1))
            && !state.is_selected(tessera_core::layout::WindowId::new(3))
    );
}
