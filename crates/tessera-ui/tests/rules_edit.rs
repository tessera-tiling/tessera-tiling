// SPDX-License-Identifier: GPL-3.0-or-later
//! What the rules page and the rule editor decide without a toolkit: one engine takes a rule
//! away and puts it back, a rule form that names a title match without the title is refused,
//! and the note under the default says the same thing in every language.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::rule_form::{RuleForm, RuleMatch, RuleTarget, removal};
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, RuleAsk, RuleSource, RulesState,
};

mod common;

use common::rules::{assignment, model_of};

/// `model` once `change` is written, as a session that keeps the rules in these two lists.
fn applied(model: &PreferencesModel, change: &PreferencesChange) -> PreferencesModel {
    let mut next = model.clone();
    match change {
        PreferencesChange::RemoveFloatingRule { index } => {
            next.floating.applications.remove(*index);
        }
        PreferencesChange::RemoveWorkspaceAssignment { index } => {
            next.workspace_assignment_rows.remove(*index);
        }
        PreferencesChange::SetFloatingRuleTitles { index, titles } => {
            next.floating.applications[*index].window_titles = titles.clone();
        }
        PreferencesChange::SetWorkspaceAssignments(rows) => {
            next.workspace_assignment_rows = rows.clone();
        }
        PreferencesChange::RestoreFloatingRule { removed } => {
            let at = removed.index.min(next.floating.applications.len());
            next.floating
                .applications
                .insert(at, removed.bundle.clone());
        }
        PreferencesChange::RestoreWorkspaceAssignment { index, row } => {
            let at = (*index).min(next.workspace_assignment_rows.len());
            next.workspace_assignment_rows.insert(at, row.clone());
        }
        other => panic!("not a removal or an undo: {other:?}"),
    }
    next
}

type Sent = Rc<RefCell<Vec<PreferencesChange>>>;

fn state_over(model: PreferencesModel, localizer: Localizer) -> (RulesState, Sent) {
    let state = RulesState::new(
        model,
        Rc::new(localizer),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    (state, Sent::default())
}

/// The session takes the change `ask` stands for: it is sent and the state settles on it.
fn taken(state: &RulesState, sent: &Sent, ask: RuleAsk) {
    sent.borrow_mut().push(ask.change.clone());
    state.settle(ask, &Ok(())).expect("the session writes it");
}

/// Three floating rules (one with two titles) and two workspace assignments (one with two titles):
/// every shape of removal the list knows, in both lists.
fn both_lists() -> PreferencesModel {
    let mut model = model_of(&[
        ("firefox", &[]),
        ("mail", &["Inbox", "Drafts"]),
        ("notes", &[]),
    ]);
    model.workspace_assignment_rows = vec![
        assignment("slack", &[], 1, true),
        assignment("chat", &["Ana".to_owned(), "Bia".to_owned()], 2, true),
    ];
    model
}

#[test]
fn rules_edit_removal_and_undo_match_for_floating_and_assignment() {
    let model = both_lists();
    let before = model.rules().rows;
    assert_eq!(before.len(), 7, "two titles of a rule are two rows");
    assert!(
        before
            .iter()
            .any(|row| matches!(row.source, RuleSource::Floating { .. }))
            && before
                .iter()
                .any(|row| matches!(row.source, RuleSource::Assignment { .. })),
        "the list holds rules of both sources"
    );

    for position in 0..before.len() {
        // The one function that builds the removal and its undo.
        let (change, undo) = removal(&model, position).expect("a row of the list");
        let after = applied(&model, &change);
        let restore = undo.restore(&after);
        assert_eq!(
            applied(&after, &restore).rules().rows,
            before,
            "row {position}: the undo of the form's removal puts everything back"
        );

        // The page's state takes the same way.
        let (state, sent) = state_over(model.clone(), Localizer::with_locale("en"));
        taken(&state, &sent, state.ask_remove(position).expect("a row"));
        assert_eq!(
            state.rows(),
            after.rules().rows,
            "row {position}: equal models after the removal"
        );
        taken(&state, &sent, state.ask_undo().expect("an undo to ask for"));
        assert_eq!(
            state.rows(),
            before,
            "row {position}: equal models after the undo"
        );
        assert_eq!(
            *sent.borrow(),
            vec![change, restore],
            "row {position}: the state sends the removal and the undo the form builds"
        );
    }

    let (state, sent) = state_over(model.clone(), Localizer::with_locale("en"));
    assert!(removal(&model, before.len()).is_none());
    assert!(
        state.ask_remove(before.len()).is_none(),
        "a position past the list asks for nothing"
    );
    assert!(sent.borrow().is_empty(), "nothing is sent for no row");
    assert!(!state.has_undo());
}

#[test]
fn expiring_undo_discards_the_saved_rule() {
    let (state, sent) = state_over(model_of(&[("firefox", &[])]), Localizer::with_locale("en"));
    taken(&state, &sent, state.ask_remove(0).expect("a row"));
    assert!(state.has_undo());
    state.forget_undo();
    assert!(!state.has_undo());
    assert!(
        state.ask_undo().is_none(),
        "the expired undo asks for nothing"
    );
    assert_eq!(sent.borrow().len(), 1);
}

#[test]
fn a_rule_form_with_a_title_kind_and_no_title_is_refused() {
    let (state, sent) = state_over(model_of(&[("firefox", &[])]), Localizer::with_locale("en"));
    let target = RuleTarget::Edit {
        source: RuleSource::Floating { index: 0 },
        title_position: 0,
    };

    for match_by in [RuleMatch::TitleContains, RuleMatch::TitleExact] {
        let form = RuleForm {
            app: "Notes".into(),
            match_by,
            floats: true,
            ..RuleForm::default()
        };
        assert!(form.by_title());
        assert!(!form.can_save(), "{match_by:?} needs its title");
        assert!(!state.editor_plan(&form).save_enabled);
        assert_eq!(form.save_change(RuleTarget::New), None);
        assert_eq!(form.save_change(target), None);

        let titled = RuleForm {
            title: "inbox".into(),
            ..form
        };
        assert!(titled.can_save());
        assert!(state.editor_plan(&titled).save_enabled);
        assert!(titled.save_change(RuleTarget::New).is_some());
        assert!(titled.save_change(target).is_some());
    }
    assert!(sent.borrow().is_empty(), "a refused form sends nothing");
}

#[test]
fn default_flips_text_does_not_depend_on_the_language() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let float = localizer.text("ui-rules-effect-float");
        let tile = localizer.text("ui-rules-effect-tile");
        let (state, _) = state_over(model_of(&[("firefox", &[]), ("mail", &[])]), localizer);

        let blacklist = state.default_flips_text(true);
        let whitelist = state.default_flips_text(false);
        assert!(
            blacklist.contains(&float) && !blacklist.contains(&tile),
            "{locale}: the float default says the float word: {blacklist:?}"
        );
        assert!(
            whitelist.contains(&tile) && !whitelist.contains(&float),
            "{locale}: the tile default says the tile word: {whitelist:?}"
        );
        assert_eq!(
            state.default_note(),
            Some(state.default_flips_text(state.is_blacklist())),
            "{locale}: the note follows the default in effect"
        );
    }
}
