// SPDX-License-Identifier: GPL-3.0-or-later
//! What the Shortcuts page says after the last input: the announcement a screen reader hears,
//! where the focus goes back to and why a combination the page refuses shows under its row.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::combination_label;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::shortcuts::{ShortcutsPageState, page_id};
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextArg, TextRef, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

const FOCUS: &str = "focus-main";

/// What the session does with a change: takes it, refuses it, or fails to write it.
#[derive(Clone)]
enum Outcome {
    Take,
    Refuse(&'static str),
    NotSave,
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn row_id(command: &str) -> NodeId {
    page_id(&content()).child("list").keyed("row", command)
}

fn recorder() -> NodeId {
    row_id(FOCUS).child("controls").child("recorder")
}

fn more() -> NodeId {
    row_id(FOCUS).child("controls").child("more")
}

/// A page whose session holds `<Alt>j` on `FOCUS` and applies the combination of every change
/// it takes, the way the real session does.
fn page(outcome: Outcome) -> Rig<ShortcutsPageState> {
    page_on(outcome, Default::default())
}

fn page_on(
    outcome: Outcome,
    names: tessera_ui::preferences::ModifierNames,
) -> Rig<ShortcutsPageState> {
    let mut model = PreferencesModel::new(&english());
    model.general.terms.modifier_names = names;
    model
        .shortcuts
        .command_accelerators
        .insert(FOCUS.into(), "<Alt>j".into());
    let session = Rc::new(RefCell::new(model));
    let held = Rc::clone(&session);
    let page = ShortcutsPageState::new(
        content(),
        english(),
        Box::new(move || held.borrow().clone()),
    );
    let mut state = Rig::new(page, move |change| {
        match &outcome {
            Outcome::Refuse(reason) => {
                return Err(ChangeFailure::Rejected((*reason).to_owned()));
            }
            Outcome::NotSave => {
                return Err(ChangeFailure::NotSaved {
                    message: "not written".into(),
                    detail: "disk full".into(),
                });
            }
            Outcome::Take => {}
        }
        let (command, accelerator) = match change {
            PreferencesChange::SetShortcut {
                shortcut,
                accelerator,
            } => (shortcut.action_id().to_owned(), accelerator),
            PreferencesChange::SetCommandShortcut {
                command,
                accelerator,
            } => (command, accelerator),
            other => panic!("the page asked for {other:?}"),
        };
        session
            .borrow_mut()
            .shortcuts
            .command_accelerators
            .insert(command, accelerator);
        Ok(())
    });
    // The row is listed once the filter shows every command.
    state.on_event(
        &page_id(&content())
            .child("filter-row")
            .child("filters")
            .keyed("chip", "all"),
        Edit::Press,
    );
    state
}

fn name(tree: &Tree) -> TextRef {
    tree.get(&row_id(FOCUS))
        .and_then(|row| row.text.clone())
        .expect("the row is named")
}

fn said(action: TextRef, id: tessera_i18n::Message, combination: Option<&str>) -> TextRef {
    let text = TextRef::new(id).arg("action", TextArg::Text(action));
    match combination {
        Some(combination) => text.arg("combination", TextArg::Data(combination.to_owned())),
        None => text,
    }
}

fn keys(accelerator: &str, localizer: &Localizer) -> String {
    combination_label(accelerator, localizer).expect("the combination parses")
}

#[test]
fn a_recorded_combination_is_announced_with_its_action_and_its_keys_in_words() {
    let mut state = page(Outcome::Take);

    state.on_event(&recorder(), Edit::Text("<Control><Alt>x".into()));

    assert_eq!(
        state.announcement(),
        Some(&said(
            name(state.tree()),
            tessera_i18n::ids::UI_SHORTCUT_ANNOUNCE_SET,
            Some(&keys("<Control><Alt>x", &english()))
        ))
    );
}

#[test]
fn turning_a_command_off_is_announced_without_a_combination() {
    let mut state = page(Outcome::Take);

    state.on_event(&more(), Edit::Choice(1));

    assert_eq!(
        state.announcement(),
        Some(&said(
            name(state.tree()),
            tessera_i18n::ids::UI_SHORTCUT_ANNOUNCE_DISABLED,
            None
        ))
    );
}

#[test]
fn a_refused_combination_announces_the_one_that_stays() {
    let mut state = page(Outcome::Refuse("taken"));

    state.on_event(&recorder(), Edit::Text("<Control>a".into()));
    let failure = state.refusals().pop().expect("the session refused");

    assert_eq!(failure, ChangeFailure::Rejected("taken".into()));
    assert_eq!(
        state.announcement(),
        Some(&said(
            name(state.tree()),
            tessera_i18n::ids::UI_SHORTCUT_ANNOUNCE_SET,
            Some(&keys("<Alt>j", &english()))
        )),
        "the refused combination is never announced as the shortcut"
    );
}

#[test]
fn the_announcement_lasts_until_the_next_input() {
    let mut state = page(Outcome::Take);
    state.on_event(&recorder(), Edit::Text("<Alt>k".into()));
    assert!(state.announcement().is_some());

    // A combination the grammar refuses asks nothing of the session, so it has nothing to say
    // but the note under the row.
    state.on_event(&recorder(), Edit::Text("k".into()));

    assert_eq!(state.announcement(), None);
}

#[test]
fn a_change_the_session_refused_goes_back_as_the_failure_and_is_not_said_under_its_row() {
    let mut state = page(Outcome::Refuse("taken"));
    let note = row_id(FOCUS).child("refusal");

    state.on_event(&recorder(), Edit::Text("<Alt>k".into()));
    let failure = state.refusals().pop().expect("the session refused");

    assert_eq!(failure, ChangeFailure::Rejected("taken".into()));
    assert_eq!(
        state.tree().get(&recorder()).map(|node| node.state.clone()),
        Some(NodeState::Text("<Alt>j".into())),
        "the tree shows the confirmed combination"
    );
    assert!(
        state.tree().get(&note).is_none(),
        "the feedback band says it, not the row"
    );
}

#[test]
fn a_combination_the_page_refuses_itself_is_said_under_its_row() {
    let mut state = page(Outcome::Take);
    let note = row_id(FOCUS).child("refusal");

    state.on_event(&recorder(), Edit::Text("k".into()));

    let shown = state.tree().get(&note).expect("the row says why");
    assert_eq!(shown.kind, NodeKind::Note);
    assert_eq!(
        shown.text,
        Some(tessera_ui::preferences::pages::recorder::modifier_hint(
            Default::default()
        ))
    );
}

#[test]
fn a_value_the_session_could_not_write_is_left_to_the_window() {
    let mut state = page(Outcome::NotSave);

    state.on_event(&recorder(), Edit::Text("<Alt>k".into()));
    let failure = state.refusals().pop().expect("the session refused");

    assert!(failure.is_not_saved());
    assert!(
        state.tree().get(&row_id(FOCUS).child("refusal")).is_none(),
        "the window's band says it, not the row"
    );
}

#[test]
fn the_focus_goes_back_to_the_recorder_of_the_row_the_input_ended() {
    let mut state = page(Outcome::Take);
    assert_eq!(state.focus_return(), None);

    state.on_event(&recorder(), Edit::Text("<Alt>k".into()));
    assert_eq!(state.focus_return(), Some(&recorder()));

    state.on_event(&more(), Edit::Choice(1));
    assert_eq!(state.focus_return(), Some(&recorder()));

    state.on_event(&recorder(), Edit::Text("k".into()));
    assert_eq!(
        state.focus_return(),
        Some(&recorder()),
        "a refused combination ends the recording too"
    );

    state.on_event(
        &page_id(&content())
            .child("filter-row")
            .child("filters")
            .keyed("chip", "all"),
        Edit::Press,
    );
    assert_eq!(state.focus_return(), None, "the next input replaces it");
}

#[test]
fn the_combination_is_announced_in_the_language_the_page_speaks() {
    let german = Rc::new(Localizer::with_locale("de"));
    let mut state = page(Outcome::Take);
    state.set_localizer(Rc::clone(&german));

    state.on_event(&recorder(), Edit::Text("<Control>space".into()));

    let combination = keys("<Control>space", &german);
    assert!(combination.contains("Leertaste"), "{combination}");
    assert_eq!(
        state.announcement(),
        Some(&said(
            name(state.tree()),
            tessera_i18n::ids::UI_SHORTCUT_ANNOUNCE_SET,
            Some(&combination)
        ))
    );
}

/// A page on a session that counts what it is asked, with the chords `reserved` names refused
/// before the session hears of them.
fn reserving(reserved: fn(&str) -> bool) -> (Rig<ShortcutsPageState>, Rc<Cell<usize>>) {
    let mut model = PreferencesModel::new(&english());
    model
        .shortcuts
        .command_accelerators
        .insert(FOCUS.into(), "<Alt>j".into());
    let asked = Rc::new(Cell::new(0));
    let count = Rc::clone(&asked);
    let page = ShortcutsPageState::new(content(), english(), Box::new(move || model.clone()))
        .with_reserved(Box::new(reserved));
    let mut state = Rig::new(page, move |_| {
        count.set(count.get() + 1);
        Ok(())
    });
    state.on_event(
        &page_id(&content())
            .child("filter-row")
            .child("filters")
            .keyed("chip", "all"),
        Edit::Press,
    );
    (state, asked)
}

fn app_menu(accelerator: &str) -> bool {
    accelerator == "<Control>q"
}

#[test]
fn a_reserved_combination_is_said_under_its_row_and_never_reaches_the_session() {
    let (mut state, asked) = reserving(app_menu);
    let note = row_id(FOCUS).child("refusal");

    state.on_event(&recorder(), Edit::Text("<Control>q".into()));

    assert_eq!(asked.get(), 0, "the session is never asked");
    let shown = state.tree().get(&note).expect("the row says why");
    assert_eq!(shown.kind, NodeKind::Note);
    assert_eq!(
        shown.text,
        Some(TextRef::new(
            tessera_i18n::ids::UI_SHORTCUT_COLLISION_SYSTEM
        ))
    );
    assert_eq!(
        state.tree().get(&recorder()).map(|node| node.state.clone()),
        Some(NodeState::Text("<Alt>j".into())),
        "the tree keeps the confirmed combination"
    );
    assert_eq!(
        state.announcement(),
        None,
        "a refused combination is not announced"
    );
    assert_eq!(state.focus_return(), Some(&recorder()));

    state.on_event(&recorder(), Edit::Text("<Control>w".into()));
    assert_eq!(asked.get(), 1, "another combination is sent");
    assert!(
        state.tree().get(&note).is_none(),
        "the next combination clears the refusal"
    );
}

#[test]
fn turning_a_command_off_is_never_reserved() {
    let (mut state, asked) = reserving(|_| true);

    state.on_event(&recorder(), Edit::Text(String::new()));

    assert_eq!(asked.get(), 1);
}

#[test]
fn nothing_is_reserved_unless_the_composition_root_says_so() {
    let mut state = page(Outcome::Take);

    state.on_event(&recorder(), Edit::Text("<Control>q".into()));

    assert!(state.announcement().is_some());
    assert!(state.tree().get(&row_id(FOCUS).child("refusal")).is_none());
}

#[test]
fn bare_key_hint_names_the_session_modifiers() {
    use tessera_ui::preferences::ModifierNames::{Glyphs, Super, Win};
    for (names, expected) in [
        (Win, "Include Ctrl, Alt or Win in the combination."),
        (Super, "Include Ctrl, Alt or Super in the combination."),
        (Glyphs, "Include ⌃, ⌥ or ⌘ in the combination."),
    ] {
        let mut state = page_on(Outcome::Take, names);
        state.on_event(&recorder(), Edit::Text("k".into()));
        let note = state.tree().get(&row_id(FOCUS).child("refusal")).unwrap();
        assert_eq!(note.text.as_ref().unwrap().resolve(&english()), expected);
    }
}
