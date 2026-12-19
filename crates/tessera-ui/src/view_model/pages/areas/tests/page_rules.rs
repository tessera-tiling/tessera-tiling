// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use super::super::*;
use crate::preferences::*;

fn row(app: &str, window: u64, area: u32, output: u32, floating: bool) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: None,
        placement: Some(WindowPlacement {
            output: Some(output),
            state: if floating {
                crate::preferences::PlacementState::Floating
            } else {
                crate::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.workspace_layout_rows = ["Work", "Dev"]
        .iter()
        .zip(0..)
        .map(|(name, workspace)| WorkspaceLayoutRow {
            workspace,
            name: (*name).to_owned(),
            layout: LayoutId::ALL[0],
        })
        .collect();
    model
}

fn rows() -> [OpenWindowRow; 3] {
    [
        row("a", 1, 0, 1, false),
        row("b", 2, 0, 1, true),
        row("c", 3, 1, 2, false),
    ]
}

fn state(model: &PreferencesModel) -> AreasState {
    let areas = model
        .workspace_layout_rows
        .iter()
        .map(|row| (row.workspace, row.name.clone()))
        .collect();
    AreasState::new(areas, &rows(), 0)
}

fn unavailable_areas(model: &mut PreferencesModel) {
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
}

#[test]
fn areas_state_offers_row_destinations_and_card_texts() {
    let model = model();
    let l = Localizer::with_locale("en");
    let state = state(&model);
    let first = state.groups()[0].windows[0].clone();
    let second = state.groups()[1].windows[0].clone();
    assert!(state.offers_moves(&model));
    // A row offers every destination but the area its window is in.
    assert_eq!(
        state.row_destinations(&model, &first),
        [(1, "Dev".to_owned())]
    );
    assert_eq!(
        state.row_destinations(&model, &second),
        [(0, "Work".to_owned())]
    );
    let cards = state.cards(&model);
    let texts = state.board_texts(&cards, &model, &l);
    assert_eq!(texts.empty, None);
    assert_eq!(texts.cards.len(), 2);
    assert_eq!(texts.cards[0].name, "Work");
    assert_eq!(texts.cards[0].label, cards[0].label(&l));
    assert_eq!(texts.cards[0].here, cards[0].here_text(&l));
    assert_eq!(texts.cards[1].here, None);
    assert_eq!(
        texts.cards[0].lines,
        [format!(
            "{} · {}",
            cards[0].counts(&l),
            cards[0].floating_text(&l)
        )]
    );
    assert_eq!(texts.cards[1].lines, [cards[1].counts(&l)]);
}

#[test]
fn no_card_at_all_is_one_sentence() {
    let model = model();
    let l = Localizer::with_locale("en");
    let state = AreasState::new(Vec::new(), &[], 0);
    let texts = state.board_texts(&state.cards(&model), &model, &l);
    assert_eq!(texts.empty, Some(l.text("ui-areas-no-area")));
    assert!(texts.cards.is_empty());
}

#[test]
fn a_page_with_one_area_has_nowhere_to_move() {
    let model = model();
    let state = AreasState::new(vec![(0, "Work".into())], &rows(), 0);
    let window = state.groups()[0].windows[0].clone();
    assert!(!state.offers_moves(&model));
    assert!(state.row_destinations(&model, &window).is_empty());
}

#[test]
fn the_selection_bar_shows_only_with_a_selection() {
    let model = model();
    let mut state = state(&model);
    assert!(!state.has_selection());
    state.toggle(tessera_core::layout::WindowId::new(1));
    assert!(state.has_selection());
    state.toggle(tessera_core::layout::WindowId::new(1));
    assert!(!state.has_selection());
}

#[test]
fn the_page_states_no_reason_for_a_missing_destination() {
    let mut model = model();
    unavailable_areas(&mut model);
    let mut state = state(&model);
    // Cards are monitors, and with one monitor there is nowhere to go: no control.
    state.use_monitors(vec![(1, "Main".into())]);
    assert!(!state.offers_moves(&model));
    let window = state.groups()[0].windows[0].clone();
    assert!(state.row_destinations(&model, &window).is_empty());
    // The reason lives only in diagnostics: no text the board draws carries it.
    let l = Localizer::with_locale("en");
    let texts = state.board_texts(&state.cards(&model), &model, &l);
    let mut drawn: Vec<String> = texts.empty.into_iter().collect();
    for card in texts.cards {
        drawn.extend([card.label, card.name]);
        drawn.extend(card.lines);
        drawn.extend(card.here);
    }
    assert!(!drawn.is_empty());
    assert!(drawn.iter().all(|text| !text.contains("Cannot move")));
}

/// Without the window move the cards are still the monitors, to look at: no control moves
/// a window and no row offers a destination.
#[test]
fn monitors_without_a_window_move_offer_no_move_control() {
    let mut model = model();
    model.monitors = vec![(1, "Left".into()), (2, "Right".into())];
    unavailable_areas(&mut model);
    let mut state = state(&model);
    state.use_monitors_of(&model);
    assert_eq!(state.board().len(), 2);
    assert!(!state.offers_moves(&model));
    let window = state.groups()[0].windows[0].clone();
    assert!(state.row_destinations(&model, &window).is_empty());
    // With the window move the same two monitors can send windows to each other.
    model.monitor_move_targets = model.monitors.clone();
    state.use_monitors_of(&model);
    assert!(state.offers_moves(&model));
}

/// A monitor card reads as follows: its resolution, the arranged windows and the
/// floating ones; the list of one monitor offers the others as destinations.
#[test]
fn a_monitor_card_shows_its_resolution_and_counts_and_moves_go_elsewhere() {
    let mut model = model();
    model.monitor_sizes.insert(1, (2560, 1440));
    let mut state = state(&model);
    state.use_monitors(vec![(1, "Left".into()), (2, "Right".into())]);
    state.set_filter(AreaFilter::Area(1));
    let l = Localizer::with_locale("en");
    let cards = state.cards(&model);
    let texts = state.board_texts(&cards, &model, &l);
    assert_eq!(
        texts.cards[0].lines,
        [format!(
            "2560 × 1440 · {} · {}",
            cards[0].counts(&l),
            cards[0].floating_text(&l)
        )]
    );
    // No size known and no floating window: the count alone.
    assert_eq!(texts.cards[1].lines, [cards[1].counts(&l)]);
    assert_eq!(state.destinations(), [(2, "Right".to_owned())]);
    assert!(state.offers_moves(&model));
    // The window on monitor 1 may go to monitor 2 only.
    let window = state.groups()[0].windows[0].clone();
    assert_eq!(
        state.row_destinations(&model, &window),
        [(2, "Right".to_owned())]
    );
}

#[test]
fn the_list_shows_the_windows_of_the_card_in_area_or_monitor_terms() {
    let model = model();
    let mut state = state(&model);
    let ids = |state: &AreasState, card| -> Vec<u64> {
        state
            .windows_on_card(card)
            .iter()
            .map(|w| w.window.raw())
            .collect()
    };
    assert_eq!(ids(&state, 0), [1, 2]);
    assert_eq!(ids(&state, 1), [3]);
    // Cards that are monitors: the same windows, grouped by their output.
    state.use_monitors(vec![(1, "Left".into()), (2, "Right".into())]);
    assert_eq!(ids(&state, 1), [1, 2]);
    assert_eq!(ids(&state, 2), [3]);
}

#[test]
fn the_list_opens_on_the_card_the_session_is_on_else_the_first() {
    let model = model();
    let cards = state(&model).cards(&model);
    assert_eq!(initial_card(&cards), Some(0));
    let mut elsewhere = cards.clone();
    elsewhere[0].here = false;
    elsewhere[1].here = true;
    assert_eq!(initial_card(&elsewhere), Some(1));
    elsewhere[1].here = false;
    assert_eq!(initial_card(&elsewhere), Some(0));
    assert_eq!(initial_card(&[]), None);
}

/// The pop-up offers the cycle, plus the layout in use when the cycle lacks it.
#[test]
fn a_card_offers_the_cycle_and_the_layout_in_use() {
    let cycle = [LayoutId::ALL[0], LayoutId::ALL[1]];
    assert_eq!(layout_options(&cycle, LayoutId::ALL[1]), cycle);
    assert_eq!(
        layout_options(&cycle, LayoutId::ALL[2]),
        [LayoutId::ALL[0], LayoutId::ALL[1], LayoutId::ALL[2]]
    );
}

/// One card takes the whole row: empty cells only keep the cards of a later row narrow.
#[test]
fn one_card_takes_the_whole_row() {
    assert_eq!(filler_cells(1, 1, 3), 0);
    assert_eq!(filler_cells(2, 2, 3), 0);
    assert_eq!(filler_cells(4, 1, 3), 2);
    assert_eq!(filler_cells(3, 3, 3), 0);
}

#[test]
fn a_card_names_its_arranged_apps_then_its_floating_ones() {
    let mut rows = rows().to_vec();
    rows.push(row("d", 4, 0, 1, true));
    rows[0].app_name = Some("Alpha".into());
    let unresolved = |app: &str| app.to_uppercase();
    let area = card_apps(&rows, 0, false, unresolved);
    assert_eq!(area.tiled, ["Alpha"]);
    assert_eq!(area.floating, ["B", "D"]);
    let monitor = card_apps(&rows, 2, true, unresolved);
    assert_eq!(monitor.tiled, ["C"]);
    assert!(monitor.floating.is_empty());
    rows[1].placement = None;
    assert_eq!(card_apps(&rows, 0, false, unresolved).floating, ["D"]);
}

#[test]
fn the_page_lists_the_states_the_session_observed() {
    let mut observed = row("a", 1, 0, 1, false);
    observed.placement = observed.placement.map(|placement| WindowPlacement {
        main_pane: true,
        sticky: true,
        scratchpad: true,
        zoomed: true,
        ..placement
    });
    let (windows, _) = super::super::rows::windows_of(&[observed, row("b", 2, 0, 1, false)]);
    let flags = |window: &AreaWindow| {
        [
            window.main_pane,
            window.sticky,
            window.scratchpad,
            window.zoomed,
        ]
    };
    assert_eq!(flags(&windows[0]), [true; 4]);
    assert_eq!(flags(&windows[1]), [false; 4]);
}
