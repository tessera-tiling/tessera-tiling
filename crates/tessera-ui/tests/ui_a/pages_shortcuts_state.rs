// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Shortcuts page: every neutral event the page takes, the tree it answers
//! with and what it asks the session for.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::shortcuts::{ShortcutsPageState, page_id};
use tessera_ui::preferences::sections::shortcut_change;
use tessera_ui::preferences::{
    ChangeFailure, PreferencesChange, PreferencesModel, ShortcutCollisionRow, ShortcutsPaneModel,
    command_label,
};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

/// Every change the session was asked for, in order.
type Asked = Rc<RefCell<Vec<PreferencesChange>>>;
/// The model the session holds, which a test edits to say what the session did.
type Session = Rc<RefCell<PreferencesModel>>;

const FOCUS: &str = "focus-main";
/// Who holds the combination of the row in conflict.
const OWNER: &str = "Some App";

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&english());
    model.shortcuts.modifier_groups[0] = Some(vec!["control".into()]);
    model.shortcuts.modifier_groups[1] = Some(vec!["option".into()]);
    model.shortcuts.modifier_groups[2] = None;
    model.shortcuts.modifier_groups[3] = None;
    model
        .shortcuts
        .command_accelerators
        .insert(FOCUS.into(), "<Alt>j".into());
    model
}

/// A page over `model` whose session takes every change, or refuses it with `refusal`.
fn page_over(
    model: PreferencesModel,
    refusal: Option<&'static str>,
) -> (Rig<ShortcutsPageState>, Asked, Session) {
    let asked: Asked = Rc::default();
    let log = Rc::clone(&asked);
    let session: Session = Rc::new(RefCell::new(model));
    let held = Rc::clone(&session);
    let state = ShortcutsPageState::new(
        content(),
        english(),
        Box::new(move || held.borrow().clone()),
    );
    let rig = Rig::new(state, move |change| {
        log.borrow_mut().push(change);
        match refusal {
            Some(reason) => Err(ChangeFailure::Rejected(reason.to_owned())),
            None => Ok(()),
        }
    });
    (rig, asked, session)
}

fn page() -> (Rig<ShortcutsPageState>, Asked, Session) {
    page_over(model(), None)
}

fn node<'a>(tree: &'a Tree, id: &NodeId) -> &'a TreeNode {
    tree.get(id).unwrap_or_else(|| panic!("{id} is declared"))
}

fn missing(tree: &Tree, id: &NodeId) -> bool {
    tree.get(id).is_none()
}

fn row_id(command: &str) -> NodeId {
    page_id(&content()).child("list").keyed("row", command)
}

fn chip(key: &str) -> NodeId {
    page_id(&content())
        .child("filter-row")
        .child("filters")
        .keyed("chip", key)
}

fn group_key(group: u8, key: &str) -> NodeId {
    page_id(&content())
        .child("bases")
        .keyed("group", group.to_string())
        .child("keys")
        .keyed("key", key)
}

fn refusal(group: u8) -> NodeId {
    page_id(&content())
        .child("bases")
        .keyed("group", group.to_string())
        .child("refusal")
}

fn listed(tree: &Tree) -> Vec<String> {
    node(tree, &page_id(&content()).child("list"))
        .children
        .iter()
        .filter_map(|row| row.id.key("row").map(str::to_owned))
        .collect()
}

fn checked(tree: &Tree) -> Vec<String> {
    node(
        tree,
        &page_id(&content()).child("filter-row").child("filters"),
    )
    .children
    .iter()
    .filter(|chip| chip.state == NodeState::Checked(true))
    .filter_map(|chip| chip.id.key("chip").map(str::to_owned))
    .collect()
}

#[test]
fn the_page_opens_on_the_main_commands_with_the_bases_closed() {
    let (state, asked, _) = page();

    assert_eq!(checked(state.tree()), ["primary"]);
    assert!(!listed(state.tree()).is_empty());
    assert_eq!(
        node(state.tree(), &page_id(&content()).child("bases")).state,
        NodeState::Checked(false)
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn pressing_a_chip_shows_its_group_and_marks_the_chip() {
    let (mut state, asked, _) = page();

    state.on_event(&chip("all"), Edit::Press);
    assert_eq!(checked(state.tree()), ["all"]);
    assert!(listed(state.tree()).contains(&FOCUS.to_owned()));

    state.on_event(&chip("layouts"), Edit::Press);
    assert_eq!(checked(state.tree()), ["layouts"]);
    assert!(
        listed(state.tree())
            .iter()
            .all(|command| command.contains("layout") || command.contains("main"))
    );

    state.on_event(&chip("nowhere"), Edit::Press);
    assert_eq!(
        checked(state.tree()),
        ["layouts"],
        "an unknown chip is ignored"
    );
    state.on_event(&chip("all"), Edit::Text("x".into()));
    assert_eq!(
        checked(state.tree()),
        ["layouts"],
        "a chip takes a press only"
    );
    assert!(
        asked.borrow().is_empty(),
        "a filter asks the session nothing"
    );
}

#[test]
fn a_search_looks_through_every_group_and_clear_goes_back_to_the_chip() {
    let (mut state, _, _) = page();
    let search = page_id(&content()).child("filter-row").child("search");
    let clear = page_id(&content()).child("filter-row").child("clear");
    assert!(missing(state.tree(), &clear));

    state.on_event(&search, Edit::Text("focus".into()));
    assert_eq!(
        node(state.tree(), &search).state,
        NodeState::Text("focus".into())
    );
    assert!(
        checked(state.tree()).is_empty(),
        "no chip is in use while searching"
    );
    assert!(
        listed(state.tree()).contains(&FOCUS.to_owned()),
        "the search ignores the group"
    );

    state.on_event(&clear, Edit::Press);
    assert_eq!(
        node(state.tree(), &search).state,
        NodeState::Text(String::new())
    );
    assert_eq!(checked(state.tree()), ["primary"]);
    assert!(missing(state.tree(), &clear));

    state.on_event(&search, Edit::Press);
    assert_eq!(
        node(state.tree(), &search).state,
        NodeState::Text(String::new())
    );
}

#[test]
fn the_recorder_sends_the_combination_and_an_empty_one_turns_the_command_off() {
    let (mut state, asked, _) = page();
    state.on_event(&chip("all"), Edit::Press);
    let recorder = row_id(FOCUS).child("controls").child("recorder");

    state.on_event(&recorder, Edit::Text(" <Control><Alt>x ".into()));
    state.on_event(&recorder, Edit::Text(String::new()));
    state.on_event(&recorder, Edit::Press);

    assert_eq!(
        *asked.borrow(),
        [
            shortcut_change(FOCUS, "<Control><Alt>x".into()),
            shortcut_change(FOCUS, String::new()),
        ],
        "the combination is normalized, empty disables, a press asks nothing"
    );
}

#[test]
fn a_combination_the_grammar_refuses_is_said_under_its_row_until_the_next_one() {
    let (mut state, asked, _) = page();
    state.on_event(&chip("all"), Edit::Press);
    let recorder = row_id(FOCUS).child("controls").child("recorder");
    let note = row_id(FOCUS).child("refusal");

    state.on_event(&recorder, Edit::Text("<Hyper>j".into()));
    assert_eq!(
        node(state.tree(), &note).text,
        Some(TextRef::new(
            tessera_i18n::ids::ERROR_UI_SHORTCUT_ACCELERATOR_INVALID
        ))
    );
    assert_eq!(node(state.tree(), &note).kind, NodeKind::Note);
    assert!(asked.borrow().is_empty(), "nothing reaches the session");
    assert!(missing(
        state.tree(),
        &row_id("cycle-layout").child("refusal")
    ));

    state.on_event(&recorder, Edit::Text("<Alt>j".into()));
    assert!(
        missing(state.tree(), &note),
        "a valid combination clears it"
    );
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn a_bare_key_says_a_modifier_is_needed_and_keeps_recording() {
    let (mut state, asked, _) = page();
    state.on_event(&chip("all"), Edit::Press);
    let recorder = row_id(FOCUS).child("controls").child("recorder");
    let note = row_id(FOCUS).child("refusal");

    state.on_event(&recorder, Edit::Toggle(true));
    state.on_event(&recorder, Edit::Text("j".into()));

    assert_eq!(
        node(state.tree(), &note).text,
        Some(tessera_ui::preferences::pages::recorder::modifier_hint(
            Default::default()
        ))
    );
    assert!(
        node(state.tree(), &recorder).recording,
        "a bare key makes no combination, so the recording goes on"
    );
    assert!(asked.borrow().is_empty(), "nothing reaches the session");

    state.on_event(&recorder, Edit::Text("<Control>j".into()));
    assert_eq!(asked.borrow().len(), 1, "the full combination commits");
    assert!(
        missing(state.tree(), &note),
        "the next combination clears the note"
    );
}

#[test]
fn a_combination_the_session_refuses_comes_back_as_the_failure_and_the_tree_keeps_the_confirmed_one()
 {
    let (mut state, asked, _) = page_over(model(), Some("taken"));
    state.on_event(&chip("all"), Edit::Press);
    let recorder = row_id(FOCUS).child("controls").child("recorder");

    state.on_event(&recorder, Edit::Text("<Alt>k".into()));

    assert_eq!(state.refusals(), [ChangeFailure::Rejected("taken".into())]);
    assert_eq!(asked.borrow().len(), 1);
    assert_eq!(
        node(state.tree(), &recorder).state,
        NodeState::Text("<Alt>j".into())
    );
}

#[test]
fn more_restores_the_default_or_turns_the_command_off() {
    let (mut state, asked, _) = page();
    state.on_event(&chip("all"), Edit::Press);
    let more = row_id(FOCUS).child("controls").child("more");
    let default = ShortcutsPaneModel::new()
        .command_accelerators
        .remove(FOCUS)
        .unwrap_or_default();

    state.on_event(&more, Edit::Choice(0));
    state.on_event(&more, Edit::Choice(1));
    state.on_event(&more, Edit::Choice(2));
    state.on_event(&more, Edit::Press);

    assert_eq!(
        *asked.borrow(),
        [
            shortcut_change(FOCUS, default),
            shortcut_change(FOCUS, String::new())
        ]
    );
}

#[test]
fn a_command_the_session_cannot_back_takes_no_input() {
    let mut off = model();
    off.general
        .unavailable
        .insert(format!("shortcuts.{FOCUS}"), String::new());
    let (mut state, asked, _) = page_over(off, None);
    state.on_event(&chip("all"), Edit::Press);

    state.on_event(
        &row_id(FOCUS).child("controls").child("recorder"),
        Edit::Text("<Alt>k".into()),
    );
    state.on_event(
        &row_id(FOCUS).child("controls").child("more"),
        Edit::Choice(1),
    );

    assert!(asked.borrow().is_empty());
}

#[test]
fn the_session_changing_on_its_own_moves_the_rows_and_keeps_the_filter() {
    let (mut state, _, session) = page();
    state.on_event(&chip("all"), Edit::Press);
    let recorder = row_id(FOCUS).child("controls").child("recorder");
    assert_eq!(
        node(state.tree(), &recorder).state,
        NodeState::Text("<Alt>j".into())
    );

    session
        .borrow_mut()
        .shortcuts
        .command_accelerators
        .insert(FOCUS.into(), "<Alt>m".into());
    state.session_changed();

    assert_eq!(
        node(state.tree(), &recorder).state,
        NodeState::Text("<Alt>m".into())
    );
    assert_eq!(checked(state.tree()), ["all"]);
}

#[test]
fn the_bases_fold_opens_and_closes_on_a_press_only_and_keeps_its_body() {
    let (mut state, asked, _) = page();
    let fold = page_id(&content()).child("bases");

    state.on_event(&fold, Edit::Toggle(true));
    assert_eq!(node(state.tree(), &fold).state, NodeState::Checked(false));
    state.on_event(&fold, Edit::Press);
    assert_eq!(node(state.tree(), &fold).state, NodeState::Checked(true));
    assert!(!missing(state.tree(), &group_key(1, "control")));

    state.on_event(&fold, Edit::Press);
    assert_eq!(node(state.tree(), &fold).state, NodeState::Checked(false));
    assert!(
        !missing(state.tree(), &group_key(1, "control")),
        "the body is the children of the fold; the peer hides it while closed"
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_ticked_box_sends_the_whole_group() {
    let (mut state, asked, _) = page();
    state.on_event(&page_id(&content()).child("bases"), Edit::Press);

    state.on_event(&group_key(3, "control"), Edit::Toggle(true));
    state.on_event(&group_key(1, "shift"), Edit::Toggle(true));
    state.on_event(&group_key(1, "control"), Edit::Press);

    assert_eq!(
        *asked.borrow(),
        [
            PreferencesChange::SetModifierGroup {
                group: 3,
                modifiers: vec!["control".into()]
            },
            PreferencesChange::SetModifierGroup {
                group: 1,
                modifiers: vec!["control".into(), "shift".into()]
            },
        ]
    );
}

#[test]
fn a_group_the_page_refuses_is_said_under_it_and_nothing_is_sent() {
    let (mut state, asked, _) = page();
    state.on_event(&page_id(&content()).child("bases"), Edit::Press);

    state.on_event(&group_key(1, "control"), Edit::Toggle(false));
    assert_eq!(
        node(state.tree(), &refusal(1))
            .text
            .as_ref()
            .map(|text| text.id.as_str()),
        Some("error-ui-modifier-group-empty")
    );

    state.on_event(&group_key(3, "shift"), Edit::Toggle(true));
    assert!(
        missing(state.tree(), &refusal(1)),
        "the refusal follows the last edit"
    );
    assert_eq!(
        node(state.tree(), &refusal(3))
            .text
            .as_ref()
            .map(|text| text.id.as_str()),
        Some("error-ui-modifier-group-shift-only")
    );
    assert!(asked.borrow().is_empty());

    state.on_event(&group_key(3, "control"), Edit::Toggle(true));
    assert!(
        missing(state.tree(), &refusal(3)),
        "a group that is sent clears it"
    );
    assert_eq!(asked.borrow().len(), 1);
}

#[test]
fn a_group_the_session_refuses_comes_back_as_the_failure() {
    let (mut state, asked, _) = page_over(model(), Some("no"));
    state.on_event(&page_id(&content()).child("bases"), Edit::Press);

    state.on_event(&group_key(3, "control"), Edit::Toggle(true));

    assert_eq!(state.refusals(), [ChangeFailure::Rejected("no".into())]);
    assert_eq!(asked.borrow().len(), 1);
    assert!(
        !matches!(
            node(state.tree(), &group_key(3, "control")).state,
            NodeState::Checked(true)
        ),
        "the box shows the confirmed group"
    );
}

/// A base combination says how many shortcuts use it, so the reader knows what the group is
/// for before he ticks a box of it.
#[test]
fn a_base_combination_says_how_many_shortcuts_use_it() {
    let mut model = model();
    model.shortcuts.modifier_group_uses[0] = 3;
    let (mut state, _, _) = page_over(model, None);
    state.on_event(&page_id(&content()).child("bases"), Edit::Press);

    let uses = page_id(&content())
        .child("bases")
        .keyed("group", "1")
        .child("description");
    let text = node(state.tree(), &uses)
        .text
        .as_ref()
        .expect("the group says how many use it");
    assert_eq!(text.id, "ui-shortcuts-base-uses");
    assert_eq!(text.args, [("count", TextArg::Count(3))]);
}

/// The combination a reader hears is read as the keys of the chord: no bracket of the
/// accelerator syntax reaches the ear.
#[test]
fn the_combination_a_reader_hears_is_readable_and_names_no_bracket() {
    let (mut state, _, _) = page();
    state.on_event(
        &row_id(FOCUS).child("controls").child("recorder"),
        Edit::Text("<Control>a".into()),
    );

    let spoken = state
        .announcement()
        .expect("the change is announced")
        .resolve(&english());
    assert!(
        !spoken.contains('<') && !spoken.contains('>'),
        "the combination names no bracket: {spoken:?}"
    );
    assert!(
        spoken.contains("Alt+J"),
        "the combination is read as the keys of the chord: {spoken:?}"
    );
}

#[test]
fn an_input_that_leaves_no_command_announces_the_empty_group() {
    let (mut state, asked, _) = page();
    let search = page_id(&content()).child("filter-row").child("search");

    assert!(state.announcement().is_none(), "no input, nothing said");

    state.on_event(&search, Edit::Text("zzzzqqqq".into()));

    let expected = TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_EMPTY_ANNOUNCEMENT);
    assert_eq!(state.announcement(), Some(&expected));
    assert_eq!(
        state.announcement().unwrap().resolve(&english()),
        expected.resolve(&english())
    );
    assert!(asked.borrow().is_empty(), "a search asks nothing");
}

#[test]
fn a_row_the_reload_marks_with_a_conflict_announces_its_label_and_who_holds_it() {
    let mut model = model();
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: FOCUS.into(),
        accelerator: "<Super>j".into(),
        owner: OWNER.into(),
    });
    let (mut state, _, _) = page_over(model, None);
    state.on_event(&chip("all"), Edit::Press);
    let recorder = row_id(FOCUS).child("controls").child("recorder");

    state.on_event(&recorder, Edit::Text("<Alt>k".into()));

    let expected = TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_SHORTCUT)
        .arg("action", TextArg::Data(command_label(FOCUS, &english())))
        .arg("owner", TextArg::Data(OWNER.into()));
    assert_eq!(state.announcement(), Some(&expected));
    assert_eq!(
        state.announcement().unwrap().resolve(&english()),
        expected.resolve(&english())
    );
}

#[test]
fn the_change_button_starts_the_recording_and_hands_the_focus_to_the_recorder() {
    let (mut state, asked, _) = page();
    let controls = row_id(FOCUS).child("controls");

    state.on_event(&controls.child("change"), Edit::Press);

    assert_eq!(state.focus_return(), Some(&controls.child("recorder")));
    assert!(node(state.tree(), &controls.child("recorder")).recording);
    assert!(missing(state.tree(), &controls.child("change")));
    assert!(missing(state.tree(), &controls.child("more")));
    assert!(!missing(state.tree(), &controls.child("cancel")));
    assert!(
        asked.borrow().is_empty(),
        "nothing is asked of the session yet"
    );
}

#[test]
fn the_cancel_button_ends_the_recording_and_the_row_gets_its_controls_back() {
    let (mut state, asked, _) = page();
    let controls = row_id(FOCUS).child("controls");
    state.on_event(&controls.child("change"), Edit::Press);

    state.on_event(&controls.child("cancel"), Edit::Press);

    assert!(!node(state.tree(), &controls.child("recorder")).recording);
    assert!(!missing(state.tree(), &controls.child("change")));
    assert!(!missing(state.tree(), &controls.child("more")));
    assert!(missing(state.tree(), &controls.child("cancel")));
    assert_eq!(state.focus_return(), Some(&controls.child("recorder")));
    assert!(asked.borrow().is_empty());
}

#[test]
fn reveal_of_a_row_the_filter_and_the_search_hide_shows_every_command() {
    let (mut state, asked, _) = page();
    let search = page_id(&content()).child("filter-row").child("search");
    state.on_event(&chip("conflicts"), Edit::Press);
    state.on_event(&search, Edit::Text("no such command".into()));
    assert_eq!(state.recorder(FOCUS), None, "the row is hidden");

    assert!(state.reveal(&format!("shortcuts.{FOCUS}")));

    assert!(state.recorder(FOCUS).is_some(), "the row is on the page");
    assert_eq!(checked(state.tree()), ["all"]);
    assert_eq!(
        node(state.tree(), &search).state,
        NodeState::Text(String::new())
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn reveal_of_a_row_on_the_page_keeps_the_filter_and_the_search() {
    let (mut state, _, _) = page();
    state.on_event(&chip("all"), Edit::Press);

    assert!(!state.reveal(&format!("shortcuts.{FOCUS}")));
    assert!(!state.reveal("shortcuts.no-such-command"));

    assert_eq!(checked(state.tree()), ["all"]);
}

#[test]
fn a_filter_chip_sets_the_filter_on_every_platform() {
    let session = model();
    let mut state =
        ShortcutsPageState::new(content(), english(), Box::new(move || session.clone()));
    let all = chip("all");
    let menu = page_id(&content())
        .child("filter-line")
        .child("filter-menu");

    assert!(missing(state.tree(), &menu));
    state.on_event(&all, Edit::Press);

    assert_eq!(checked(state.tree()), ["all"]);
}

#[test]
fn search_uses_clear_button_on_every_platform_and_restores_filter_after_clear() {
    let session: Session = Rc::new(RefCell::new(model()));
    let held = Rc::clone(&session);
    let mut state = ShortcutsPageState::new(
        content(),
        english(),
        Box::new(move || held.borrow().clone()),
    );
    let search = page_id(&content()).child("filter-row").child("search");
    let clear = page_id(&content()).child("filter-row").child("clear");

    state.on_event(&search, Edit::Text("focus".into()));
    let field = node(state.tree(), &search);
    assert_eq!(field.look, tessera_ui::toolkit::component::Look::Plain);
    assert_eq!(field.state, NodeState::Text("focus".into()));
    assert!(!missing(state.tree(), &clear), "the clear button appears");

    state.on_event(&clear, Edit::Press);
    assert_eq!(
        node(state.tree(), &search).state,
        NodeState::Text(String::new())
    );
    assert_eq!(checked(state.tree()), ["primary"]);
}

#[test]
fn a_saved_base_combination_says_how_many_shortcuts_it_changed() {
    let (mut state, _, _) = page();
    state.on_event(&page_id(&content()).child("bases"), Edit::Press);

    state.on_event(&group_key(3, "control"), Edit::Toggle(true));

    assert_eq!(
        state.announcement(),
        Some(
            &TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASES_SAVED)
                .arg("count", TextArg::Count(0))
        ),
        "the session of this page keeps its rows, so no shortcut moved"
    );
}

/// "Register again": the page still offers it while the answer is on its way, and says that the
/// shortcuts work once the session has no refusal, also when that is one tick later.
#[test]
fn a_registration_that_ends_later_is_said_and_takes_the_button_away() {
    let mut refused = model();
    refused.shortcuts.collisions = vec![ShortcutCollisionRow {
        command: FOCUS.into(),
        accelerator: "<Alt>j".into(),
        owner: OWNER.into(),
    }];
    let (mut state, asked, session) = page_over(refused, None);
    let button = page_id(&content()).child("register-again");

    state.on_event(&button, Edit::Press);
    assert_eq!(*asked.borrow(), [PreferencesChange::RegisterShortcuts]);
    assert!(!missing(state.tree(), &button));
    assert_eq!(state.announcement(), None);

    session.borrow_mut().shortcuts.collisions.clear();
    state.session_changed();
    assert!(missing(state.tree(), &button));
    assert_eq!(
        state.announcement().expect("the page says how it ended").id,
        "ui-problem-registered"
    );
}
