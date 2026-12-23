// SPDX-License-Identifier: GPL-3.0-or-later
//! Where the focus goes on the Rules page when an input does not come from a control: the
//! pick by click that ends, and the save that is tried again after the session could not
//! write it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::PickStartError;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::rule_editor;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::{
    ChangeFailure, ClickPickOutcome, OpenWindowRow, OpenWindows, PreferencesChange,
    PreferencesModel, RulesState, WindowPicker,
};
use tessera_ui::toolkit::component::{NodeState, TextArg, TextRef};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn dialog_id() -> NodeId {
    rule_editor::dialog_id(&window())
}

fn app_entry() -> NodeId {
    dialog_id().child("when").child("app").child("entry")
}

fn firefox() -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app: "org.mozilla.firefox".to_owned(),
        app_name: Some("Firefox".to_owned()),
        instance: "navigator".to_owned(),
        title: Some("Mozilla Firefox".to_owned()),
        size: None,
        placement: None,
        workspace: None,
    }
}

/// A picker that starts and waits: the outcome arrives through `pick_ended`.
struct Waiting;

impl WindowPicker for Waiting {
    fn begin(&self, _done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
        Ok(())
    }

    fn cancel(&self) {}
}

/// The rules the session holds, and whether its file can be written. It answers a rule the
/// way the real session does (`tessera-app` `add_rule`: the rule joins the configuration in
/// memory, then `ConfigStore::save_or_restore` puts the configuration back when the write
/// fails): a failed write is `NotSaved` and leaves no rule behind.
#[derive(Default)]
struct Session {
    unwritable: Cell<bool>,
    rules: RefCell<Vec<String>>,
}

/// The page over `session`.
fn page_state(session: &Rc<Session>) -> Rig<RulesPageState> {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let session = Rc::clone(session);
    let state = RulesState::new(
        model.clone(),
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        Some(Rc::new(Waiting)),
    );
    let page = RulesPageState::new(window(), state, Box::new(move || model.clone()));
    Rig::new(page, move |change| {
        if let PreferencesChange::AddRule { app, .. } = change {
            session.rules.borrow_mut().push(app);
            if session.unwritable.get() {
                session.rules.borrow_mut().pop();
                return Err(ChangeFailure::NotSaved {
                    message: "disk full".to_owned(),
                    detail: "ENOSPC".to_owned(),
                });
            }
        }
        Ok(())
    })
}

fn open_editor(state: &mut RulesPageState) {
    state.open_new_rule(None, None);
}

#[test]
fn a_picked_window_sends_the_focus_to_the_application_field_of_the_editor() {
    let mut state = page_state(&Rc::default());
    open_editor(&mut state);
    state.begin_pick(Box::new(|_| {}));
    assert_eq!(state.focus_return(), None, "the pick waits where it is");

    state.pick_ended(ClickPickOutcome::Picked(Box::new(firefox())));

    let field = state.focus_return().expect("the application field").clone();
    assert_eq!(field, app_entry());
    let dialog = state.dialog().expect("the editor is open");
    assert_eq!(
        dialog.get(&field).expect("the dialog offers it").state,
        NodeState::Text("Firefox".to_owned())
    );
}

#[test]
fn a_pick_that_ends_without_a_window_leaves_the_focus_where_it_is() {
    for outcome in [
        ClickPickOutcome::Cancelled,
        ClickPickOutcome::Failed("denied".to_owned()),
    ] {
        let mut state = page_state(&Rc::default());
        open_editor(&mut state);
        state.begin_pick(Box::new(|_| {}));
        state.pick_ended(ClickPickOutcome::Picked(Box::new(firefox())));
        assert!(state.focus_return().is_some());

        state.begin_pick(Box::new(|_| {}));
        state.pick_ended(outcome);

        assert_eq!(state.focus_return(), None);
    }
}

#[test]
fn the_next_input_takes_back_the_focus_the_pick_asked_for() {
    let mut state = page_state(&Rc::default());
    open_editor(&mut state);
    state.pick_ended(ClickPickOutcome::Picked(Box::new(firefox())));

    state.on_event(&app_entry(), Edit::Text("org.gnome.Terminal".to_owned()));

    assert_eq!(state.focus_return(), None);
}

#[test]
fn a_save_the_session_could_not_write_is_tried_again_by_save_and_leaves_one_rule() {
    let session = Rc::new(Session::default());
    session.unwritable.set(true);
    let mut state = page_state(&session);
    open_editor(&mut state);
    state.on_event(&app_entry(), Edit::Text("org.mozilla.firefox".to_owned()));
    let save = dialog_id().child("footer").child("save");

    let effects = state.on_event(&save, Edit::Press);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::ShowError(_))),
        "the editor says it, the window shows no error"
    );
    assert!(
        session.rules.borrow().is_empty(),
        "the session took the rule back with the write that failed"
    );
    assert_eq!(state.announcement(), None);
    let dialog = state.dialog().expect("the editor keeps the rule");
    assert_eq!(
        dialog.get(&app_entry()).map(|entry| entry.state.clone()),
        Some(NodeState::Text("org.mozilla.firefox".to_owned())),
        "the fields stay as typed"
    );
    assert_eq!(
        dialog
            .get(&dialog_id().keyed("banner", "error"))
            .map(|banner| banner.children[0].children[0].text.clone()),
        Some(Some(
            TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_SAVE_FAILED_REASON)
                .arg("reason", TextArg::Data("disk full".to_owned()))
        ))
    );

    session.unwritable.set(false);
    let effects = state.on_event(&save, Edit::Press);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, PageEffect::ShowError(_))),
        "the editor says it, the window shows no error"
    );
    assert_eq!(
        *session.rules.borrow(),
        ["org.mozilla.firefox"],
        "exactly one rule after the retry"
    );
    assert!(state.dialog().is_none(), "the retry saves and closes");
    assert_eq!(
        state.announcement(),
        Some(&TextRef::new(tessera_i18n::ids::UI_RULES_SAVED))
    );

    open_editor(&mut state);
    assert_eq!(
        state
            .dialog()
            .and_then(|dialog| dialog.get(&app_entry()))
            .map(|entry| entry.state.clone()),
        Some(NodeState::Text(String::new())),
        "the next rule starts from an empty form"
    );
}
