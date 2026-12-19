// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule edit the AppKit sheet drives, without AppKit: the macOS Rules page forwards a
//! peer report 1:1 to the core `RulesPageState` (`preferences/pages/rules.rs `reported``),
//! and its peers only ever make `Edit::Text` from an entry, field or number node
//! (`peers/target.rs `input_of`). Rule rows declare no such node, so typed text has no row
//! target; the editor dialog the page hangs as a sheet carries the edit, and its Save is the
//! change the session persists to `tessera.yml`.
//!
//! Runs everywhere: no window, no server. The sheet chrome itself (hanging off the
//! Preferences window, width, focus) stays pinned by the native
//! `preferences_rule_editor_sheet` cases on a macOS session.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rule_editor;
use tessera_ui::preferences::pages::rules::{self, RulesPageState};
use tessera_ui::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, RulesState,
};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn model(localizer: &Localizer) -> PreferencesModel {
    let mut model = PreferencesModel::new(localizer);
    model.floating.applications = vec![FloatingBundle::new("com.example.rule")];
    model
}

fn page(emit: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>) -> Rig<RulesPageState> {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = model(&localizer);
    let snapshot = model.clone();
    let state = RulesState::new(
        model,
        Rc::clone(&localizer),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    Rig::new(
        RulesPageState::new(window(), state, Box::new(move || snapshot.clone())),
        move |change| emit(change),
    )
}

fn edit_button(page: &RulesPageState) -> NodeId {
    let row = page
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::ListRow)
        .expect("the rule is listed")
        .id
        .clone();
    rules::control_id(&row, "edit")
}

fn dialog_entry() -> NodeId {
    rule_editor::dialog_id(&window())
        .child("when")
        .child("app")
        .child("entry")
}

fn dialog_save() -> NodeId {
    rule_editor::dialog_id(&window())
        .child("footer")
        .child("save")
}

fn lists_rule(page: &RulesPageState, app: &str) -> bool {
    page.tree().nodes().any(|node| {
        node.kind == NodeKind::ListRow && format!("{:?}", node.accessible_name).contains(app)
    })
}

/// Edit on a row opens the editor the sheet shows; typed text on the row changes nothing;
/// Save sends the replacement the session persists, closes the editor and lists the rule.
#[test]
fn an_edit_opens_the_editor_and_save_replaces_the_rule() {
    let recorded = Rc::new(RefCell::new(Vec::new()));
    let emit = {
        let recorded = Rc::clone(&recorded);
        Rc::new(move |change: PreferencesChange| {
            recorded.borrow_mut().push(change);
            Ok(())
        })
    };
    let mut page = page(emit);
    let edit = edit_button(&page);

    page.on_event(&edit, Edit::Text("com.example.typed".into()));
    assert!(
        page.dialog().is_none(),
        "typed text on the row opens no editor"
    );
    assert!(
        recorded.borrow().is_empty(),
        "typed text on the row sends nothing"
    );

    page.on_event(&edit, Edit::Press);
    assert!(
        page.dialog().is_some(),
        "Edit opens the editor the sheet shows"
    );

    page.on_event(&dialog_entry(), Edit::Text("com.example.edited".into()));
    page.on_event(&dialog_save(), Edit::Press);
    assert!(page.dialog().is_none(), "Save closes the editor");
    assert!(
        matches!(recorded.borrow().as_slice(), [PreferencesChange::ReplaceRule { app, .. }] if app.as_str() == "com.example.edited"),
        "Save sends one replacement for the edited rule: {:?}",
        recorded.borrow(),
    );
    assert!(
        lists_rule(&page, "com.example.edited"),
        "the page lists the edited rule"
    );
}

/// A save the session refuses keeps the editor open with the reason and reports nothing saved.
#[test]
fn a_refused_edit_stays_open_with_its_reason_and_saves_nothing() {
    let attempted = Rc::new(RefCell::new(Vec::new()));
    let emit = {
        let attempted = Rc::clone(&attempted);
        Rc::new(move |change: PreferencesChange| {
            attempted.borrow_mut().push(change);
            Err(ChangeFailure::Rejected("refused".to_owned()))
        })
    };
    let mut page = page(emit);
    let edit = edit_button(&page);
    page.on_event(&edit, Edit::Press);
    page.on_event(&dialog_entry(), Edit::Text("com.example.edited".into()));

    page.on_event(&dialog_save(), Edit::Press);
    assert!(page.dialog().is_some(), "the refusal keeps the editor open");
    assert!(
        page.dialog()
            .expect("the editor is open")
            .nodes()
            .any(|node| format!("{:?}", node.text).contains("refused")),
        "the editor says why the save failed"
    );
    assert_eq!(
        attempted.borrow().len(),
        1,
        "the session saw the save once and refused it"
    );
    assert!(
        lists_rule(&page, "com.example.rule"),
        "the refused edit leaves the listed rule alone"
    );
    assert!(
        !lists_rule(&page, "com.example.edited"),
        "nothing about the refused edit is reported saved"
    );
}
