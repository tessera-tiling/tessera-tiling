// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::*;
use tessera_ui::*;

fn state() -> (CycleState, Localizer) {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    (CycleState::new(&model, &localizer), localizer)
}

/// The edit as the window settles it when the session takes the change: the change goes
/// out and the state follows.
fn saved(
    ask: Result<CycleAsk, CycleEdit>,
    state: &mut CycleState,
    sent: &mut Vec<PreferencesChange>,
) -> CycleEdit {
    ask.map_or_else(
        |edit| edit,
        |ask| {
            sent.push(ask.change.clone());
            state.accept(&ask)
        },
    )
}

#[test]
fn a_refresh_keeps_an_edit_the_session_has_not_applied_and_takes_an_outside_change() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.selected_layout = LayoutId::Tall;
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
    let mut state = CycleState::new(&model, &localizer);
    let mut sent = Vec::new();
    saved(state.move_to(0, 1), &mut state, &mut sent);
    let own = state.cycle().to_vec();
    assert_ne!(own, model.layouts.active_cycle);

    // The session still holds the cycle the page read: the edit is not applied yet.
    state.follow(&model, &localizer);
    assert_eq!(state.cycle(), own);

    // The session's cycle changed behind the page (a reload): it wins, and the card shown
    // (Tall, gone from the new cycle) gives way to the first one.
    state.show(1);
    assert_eq!(state.shown(), LayoutId::Tall);
    model.layouts.active_cycle = vec![LayoutId::Wide, LayoutId::Maximized];
    state.follow(&model, &localizer);
    assert_eq!(state.cycle(), [LayoutId::Wide, LayoutId::Maximized]);
    assert_eq!(state.shown(), LayoutId::Wide);
}

fn refused(ask: Result<CycleAsk, CycleEdit>) -> CycleEdit {
    ask.map_or_else(
        |edit| edit,
        |ask| ask.refused(&ChangeFailure::Rejected("refused".to_owned())),
    )
}

#[test]
fn moving_a_card_saves_the_new_cycle_and_selects_it() {
    let (mut state, _) = state();
    let before = state.cycle().to_vec();
    let mut sent = Vec::new();
    let edit = saved(state.move_to(0, 1), &mut state, &mut sent);
    assert_eq!(edit.select, Some(1));
    assert_eq!((state.cycle()[0], state.cycle()[1]), (before[1], before[0]));
    assert_eq!(
        sent,
        vec![PreferencesChange::SetLayoutCycle(state.cycle().to_vec())]
    );
    // A card dropped on its own place sends nothing.
    let mut sent = Vec::new();
    assert_eq!(
        saved(state.move_to(0, 0), &mut state, &mut sent).error,
        None
    );
    assert!(sent.is_empty());
}

#[test]
fn a_dropped_card_lands_on_its_target_in_one_saved_change() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
    let mut state = CycleState::new(&model, &localizer);
    let mut sent = Vec::new();
    let edit = saved(state.move_to(0, 2), &mut state, &mut sent);
    assert_eq!(edit.select, Some(2));
    let moved = vec![LayoutId::Wide, LayoutId::Maximized, LayoutId::Tall];
    assert_eq!(state.cycle(), moved.as_slice());
    assert_eq!(sent, vec![PreferencesChange::SetLayoutCycle(moved)]);

    // Dropped where it stands, or onto no place, the card asks for nothing.
    let mut sent = Vec::new();
    assert_eq!(
        saved(state.move_to(1, 1), &mut state, &mut sent).select,
        Some(1)
    );
    assert_eq!(
        saved(state.move_to(0, 3), &mut state, &mut sent).select,
        None
    );
    assert!(sent.is_empty());
}

#[test]
fn a_refused_cycle_is_kept_and_the_reason_shown() {
    let (state, _) = state();
    let before = state.cycle().to_vec();
    let edit = refused(state.remove_at(0));
    assert_eq!(state.cycle(), before.as_slice());
    assert_eq!(edit.error.as_deref(), Some("refused"));
    assert_eq!(edit.select, Some(0));
}

#[test]
fn the_last_card_cannot_be_removed_and_a_layout_is_added_once() {
    let (mut state, _) = state();
    let mut sent = Vec::new();
    while state.cycle().len() > 1 {
        saved(state.remove_at(0), &mut state, &mut sent);
    }
    let only = state.cycle().to_vec();
    assert_eq!(
        saved(state.remove_at(0), &mut state, &mut sent).select,
        Some(0)
    );
    assert_eq!(state.cycle(), only.as_slice());

    let other = LayoutId::DEFAULT_CYCLE
        .iter()
        .copied()
        .find(|id| *id != only[0])
        .unwrap();
    let edit = saved(state.add(other), &mut state, &mut sent);
    assert_eq!(edit.select, Some(1));
    assert_eq!(
        saved(state.add(other), &mut state, &mut sent),
        CycleEdit::default()
    );
    assert_eq!(state.cycle(), [only[0], other]);
}

#[test]
fn using_the_shown_layout_selects_it_and_a_refusal_keeps_the_old_one() {
    let (mut state, _) = state();
    let active = state.active();
    let next = state
        .cycle()
        .iter()
        .copied()
        .find(|id| *id != active)
        .unwrap();
    let position = state.cycle().iter().position(|id| *id == next).unwrap();
    state.show(position);
    assert!(!state.shown_is_active());

    assert_eq!(refused(state.use_shown()).error.as_deref(), Some("refused"));
    assert_eq!(state.active(), active);

    let mut sent = Vec::new();
    assert_eq!(
        saved(state.use_shown(), &mut state, &mut sent),
        CycleEdit::default()
    );
    assert_eq!(state.active(), next);
    assert_eq!(sent, vec![PreferencesChange::SelectLayout(next)]);
}

#[test]
fn the_line_under_a_layout_names_every_area_inside_the_sentence() {
    let localizer = Localizer::with_locale("pt-BR");
    let model = PreferencesModel::new(&localizer);
    let state = CycleState::new(&model, &localizer);
    let line = state.in_use_text(state.active()).unwrap();
    assert_eq!(line.resolve(&localizer), "Em uso em todas as áreas");
}

#[test]
fn layout_use_copy_matches_the_prototype() {
    let (_, localizer) = state();
    let line = CycleState::in_use_places_text(&["Work"]).unwrap();
    assert_eq!(line.resolve(&localizer), "Active in Work");
}
