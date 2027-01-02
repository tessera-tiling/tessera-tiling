// SPDX-License-Identifier: Elastic-2.0
//! The Window sessions page of the Preferences window: the section is offered only where saved
//! sessions exist and Pro is offered, the list with its rows, Save with its name field, Restore
//! with the launch switch, Rename, Delete with confirmation, the last report, and
//! the state machine behind its inputs.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_core::saved_session::RestoreOutcome;
use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::i18n::ids as pro_ids;
use tessera_pro::preferences::window_sessions::{self, SECTION};
use tessera_pro::preferences::window_sessions_pane::{
    WindowSessionChange, WindowSessionReport, WindowSessionRow, WindowSessionsPaneModel,
};
use tessera_pro::preferences::window_sessions_state::{
    WindowSessionsEffect, WindowSessionsPageState,
};
use tessera_ui::extension::{contributed_change, page_state, set_page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, Compact};

use crate::registered;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

pub(super) fn pane() -> WindowSessionsPaneModel {
    WindowSessionsPaneModel {
        sessions: vec![
            WindowSessionRow {
                name: "work".into(),
                entries: 5,
                saved_at: "2026-12-12 09:14".into(),
            },
            WindowSessionRow {
                name: "writing".into(),
                entries: 2,
                saved_at: "2026-12-10 18:40".into(),
            },
        ],
        misnamed_files: Vec::new(),
        restoring: false,
        report: None,
        windows: vec![(9, "Editor".into())],
        ..Default::default()
    }
}

fn model(access: FeatureAccess, sessions: Option<WindowSessionsPaneModel>) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_pro::preferences::set_access(&mut model, &access);
    if let Some(sessions) = sessions {
        set_page_state(&mut model, SECTION, &sessions);
    }
    model
}

fn change(change: WindowSessionChange) -> PreferencesChange {
    contributed_change(SECTION, &change, true)
}

pub(super) fn pro() -> PreferencesModel {
    model(
        FeatureAccess::offered(ProStatus::Licensed { holder: None }),
        Some(pane()),
    )
}

fn locked() -> PreferencesModel {
    model(
        FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
        Some(pane()),
    )
}

fn page() -> NodeId {
    window_sessions::page_id(&content())
}

fn tree_of(model: &PreferencesModel) -> Tree {
    Tree::new(window_sessions::page(
        &content(),
        model,
        &window_sessions::SessionsDraft::default(),
    ))
    .expect("the window sessions page builds")
}

fn node(tree: &Tree, id: &NodeId) -> Option<TreeNode> {
    tree.nodes().find(|n| n.id == *id).cloned()
}

fn has_text(tree: &Tree, text: &TextRef) -> bool {
    tree.nodes().any(|n| n.text.as_ref() == Some(text))
}

#[test]
fn the_lists_of_the_page_are_forms() {
    let tree = tree_of(&pro());
    for name in ["save", "sessions"] {
        let card = page().child(name).child("card");
        let card = tree.get(&card).expect("the list has a card");
        assert!(
            tessera_ui::preferences::pages::rows::is_form_list(card),
            "{name}"
        );
    }
}

#[test]
fn a_saved_shortcut_shows_one_cap_per_key() {
    registered();
    let mut sessions = pane();
    sessions
        .shortcuts
        .insert("work".into(), "<Control><Alt>1".into());
    let model = model(
        FeatureAccess::offered(ProStatus::Licensed { holder: None }),
        Some(sessions),
    );
    let tree = tree_of(&model);
    let caps: Vec<_> = tree
        .nodes()
        .filter(|node| node.look == tessera_ui::toolkit::component::Look::Keycap)
        .map(|node| {
            node.text
                .as_ref()
                .expect("a key label")
                .resolve(&model.localizer())
        })
        .collect();
    assert_eq!(caps, ["Ctrl", "Alt", "1"]);
}

#[test]
fn the_section_follows_agents_with_its_slug() {
    registered();
    assert_eq!(SECTION.id(), "window-sessions");
    let all = SectionId::all();
    let agents = all
        .iter()
        .position(|s| *s == tessera_pro::preferences::agents::SECTION)
        .unwrap();
    assert_eq!(all[agents + 1], SECTION);
    assert_eq!(SECTION.message_id(), pro_ids::UI_TAB_WINDOW_SESSIONS);
}

#[test]
fn the_section_is_offered_only_with_a_sessions_folder_and_pro_offered() {
    let offered = |model: &PreferencesModel| SECTION.offered(model);
    assert!(offered(&pro()));
    assert!(!offered(&locked()));
    assert!(!offered(&model(
        FeatureAccess::unknown_platform(),
        Some(pane())
    )));
    assert!(
        !offered(&model(
            FeatureAccess::offered(ProStatus::Licensed { holder: None }),
            None
        )),
        "a platform without saved sessions has no section"
    );
}

#[test]
fn search_finds_save_and_restore_only_when_the_section_is_offered() {
    registered();
    let localizer = Localizer::with_locale("en");
    let anchors = |model: &PreferencesModel| -> Vec<String> {
        build_search_index(&localizer)
            .offered(model)
            .entries()
            .iter()
            .filter(|entry| entry.section == SECTION)
            .map(|entry| entry.anchor.clone())
            .collect()
    };
    let shown = anchors(&pro());
    for anchor in [
        "window-sessions.save",
        "window-sessions.restore",
        "window-sessions.shortcut",
    ] {
        assert!(shown.iter().any(|a| a == anchor), "{anchor} in {shown:?}");
    }
    assert!(anchors(&model(FeatureAccess::unknown_platform(), Some(pane()))).is_empty());
}

#[test]
fn each_saved_session_is_a_row_with_its_entries_date_and_actions() {
    let tree = tree_of(&pro());
    let page = page();
    for (name, count, date) in [
        ("work", 5, "2026-12-12 09:14"),
        ("writing", 2, "2026-12-10 18:40"),
    ] {
        let row = window_sessions::row_id(&page, name);
        assert!(node(&tree, &row).is_some(), "a row for {name}");
        assert!(has_text(
            &tree,
            &TextRef::new(pro_ids::UI_WINDOW_SESSIONS_SAVED_AT)
                .arg(
                    "entries",
                    TextArg::Text(
                        TextRef::new(pro_ids::UI_WINDOW_SESSIONS_ENTRIES)
                            .arg("count", TextArg::Count(count))
                    )
                )
                .arg("date", TextArg::Data(date.into()))
        ));
        for button in [
            window_sessions::restore_id(&page, name),
            window_sessions::rename_id(&page, name),
            window_sessions::delete_id(&page, name),
        ] {
            assert!(
                node(&tree, &button).is_some_and(|n| n.enabled),
                "{button:?} is active"
            );
        }
    }
    assert!(node(&tree, &window_sessions::choose_id(&page)).is_some());
    assert_eq!(
        node(&tree, &window_sessions::launch_id(&page)).map(|n| n.state),
        Some(NodeState::Checked(true)),
        "launching missing applications is on until the reader turns it off"
    );
    let anchored: Vec<_> = tree.nodes().filter_map(|n| n.anchor.clone()).collect();
    for anchor in [
        "window-sessions.save",
        "window-sessions.restore",
        "window-sessions.shortcut",
    ] {
        assert!(anchored.iter().any(|a| a == anchor), "{anchor} on the page");
    }
    assert!(node(&tree, &page.child("locked")).is_none());
}

/// The three buttons of a row are wider than the narrow window in several languages.
#[test]
fn the_buttons_of_a_saved_session_go_under_its_name_in_the_narrow_window() {
    let tree = tree_of(&pro());
    let row = node(&tree, &window_sessions::row_id(&page(), "work")).expect("the session row");
    assert_eq!(row.layout.compact, Compact::Stack);
    assert!(row.layout.wrap, "the saved row wraps in the wide form");
    let [_, buttons] = row.children.as_slice() else {
        panic!("the row is its text and one group of buttons: {row:?}");
    };
    assert_eq!(buttons.children.len(), 3);
    let shortcut = &row.children[0].children[2];
    assert_eq!(
        shortcut.children[0].id,
        window_sessions::key_id(&page(), "work")
    );
    assert_eq!(buttons.layout.axis, Axis::Horizontal);
    assert!(buttons.layout.wrap);
}

#[test]
fn the_last_report_lists_each_application_with_its_outcome() {
    let mut with_report = pro();
    let mut sessions: WindowSessionsPaneModel = page_state(&with_report, SECTION);
    sessions.report = Some(WindowSessionReport {
        name: "work".into(),
        entries: vec![
            ("firefox".into(), RestoreOutcome::Placed),
            (
                "files".into(),
                RestoreOutcome::OutputMissing { fallback: None },
            ),
            ("notes".into(), RestoreOutcome::MovedByUser),
        ],
    });
    set_page_state(&mut with_report, SECTION, &sessions);
    let tree = tree_of(&with_report);
    assert!(has_text(
        &tree,
        &TextRef::new(pro_ids::UI_WINDOW_SESSIONS_REPORT).arg("name", TextArg::Data("work".into()))
    ));
    assert!(has_text(&tree, &TextRef::verbatim("firefox")));
    assert!(has_text(
        &tree,
        &TextRef::new(pro_ids::UI_WINDOW_SESSIONS_OUTCOME_PLACED)
    ));
    assert!(has_text(
        &tree,
        &TextRef::new(pro_ids::UI_WINDOW_SESSIONS_OUTCOME_OUTPUT_MISSING)
    ));
    assert!(has_text(
        &tree,
        &TextRef::new(tessera_i18n::ids::UI_WORKING_MOVED_BY_USER)
    ));
    assert!(!has_text(
        &tree_of(&pro()),
        &TextRef::new(pro_ids::UI_WINDOW_SESSIONS_OUTCOME_PLACED)
    ));
}

fn state(model: PreferencesModel) -> WindowSessionsPageState {
    WindowSessionsPageState::new(content(), Rc::new(move || model.clone()))
}

fn changes(effects: Vec<WindowSessionsEffect>) -> Vec<PreferencesChange> {
    effects
        .into_iter()
        .filter_map(|effect| match effect {
            WindowSessionsEffect::Change(change) => Some(change),
            _ => None,
        })
        .collect()
}

#[test]
fn save_sends_the_trimmed_name_and_restore_the_name() {
    let page = page();
    let mut sessions = state(pro());
    assert!(
        changes(
            sessions
                .handle_event(&window_sessions::save_id(&page), Edit::Press)
                .expect("a bound control")
        )
        .is_empty(),
        "an empty name saves nothing"
    );
    sessions
        .handle_event(&window_sessions::choose_id(&page), Edit::Press)
        .unwrap();
    sessions
        .handle_event(
            &window_sessions::name_field_id(&page),
            Edit::Text(" focus \n".into()),
        )
        .expect("a bound control");
    assert_eq!(
        changes(
            sessions
                .handle_event(&window_sessions::save_id(&page), Edit::Press)
                .expect("a bound control")
        ),
        [change(WindowSessionChange::Save {
            name: "focus".into(),
            windows: vec![9],
            replace: false
        })]
    );
    assert_eq!(
        changes(
            sessions
                .handle_event(&window_sessions::restore_id(&page, "work"), Edit::Press)
                .expect("a bound control")
        ),
        [change(WindowSessionChange::Restore("work".into()))]
    );
}

#[test]
fn the_launch_switch_shows_the_saved_setting_and_changes_it() {
    let switch = window_sessions::launch_id(&page());
    let shown = |sessions: &WindowSessionsPageState| node(sessions.tree(), &switch).unwrap().state;
    let mut model = pro();
    model.general.window_sessions_launch = false;
    assert_eq!(shown(&state(model)), NodeState::Checked(false));

    let mut sessions = state(pro());
    let off = PreferencesChange::SetWindowSessionsLaunch(false);
    assert_eq!(
        changes(
            sessions
                .handle_event(&switch, Edit::Toggle(false))
                .expect("a bound control")
        ),
        std::slice::from_ref(&off)
    );
    let refused = ChangeFailure::Rejected("the file is read-only".into());
    PreferencesPage::change_answered(&mut sessions, &off, &Err(refused));
    assert_eq!(shown(&sessions), NodeState::Checked(true));
    assert!(has_text(
        sessions.tree(),
        &TextRef::verbatim("the file is read-only")
    ));
}

#[test]
fn the_launch_switch_keeps_a_value_that_could_not_be_saved() {
    let switch = window_sessions::launch_id(&page());
    let shown = |sessions: &WindowSessionsPageState| node(sessions.tree(), &switch).unwrap().state;
    let held = Rc::new(RefCell::new(pro()));
    let read = Rc::clone(&held);
    let mut sessions =
        WindowSessionsPageState::new(content(), Rc::new(move || read.borrow().clone()));
    let off = PreferencesChange::SetWindowSessionsLaunch(false);
    let not_saved = ChangeFailure::NotSaved {
        message: "disk full".into(),
        detail: "no space left".into(),
    };

    PreferencesPage::change_answered(&mut sessions, &off, &Err(not_saved));
    sessions.session_changed();
    assert_eq!(shown(&sessions), NodeState::Checked(false));

    held.borrow_mut().general.window_sessions_launch = false;
    PreferencesPage::change_answered(&mut sessions, &off, &Ok(()));
    held.borrow_mut().general.window_sessions_launch = true;
    sessions.session_changed();
    assert_eq!(shown(&sessions), NodeState::Checked(true));
}

#[test]
fn the_launch_switch_keeps_an_unsaved_value_after_a_saved_one() {
    let switch = window_sessions::launch_id(&page());
    let shown = |sessions: &WindowSessionsPageState| node(sessions.tree(), &switch).unwrap().state;
    let held = Rc::new(RefCell::new(pro()));
    let read = Rc::clone(&held);
    let mut sessions =
        WindowSessionsPageState::new(content(), Rc::new(move || read.borrow().clone()));
    held.borrow_mut().general.window_sessions_launch = false;
    let off = PreferencesChange::SetWindowSessionsLaunch(false);
    PreferencesPage::change_answered(&mut sessions, &off, &Ok(()));

    let on = PreferencesChange::SetWindowSessionsLaunch(true);
    let not_saved = ChangeFailure::NotSaved {
        message: "disk full".into(),
        detail: "no space left".into(),
    };
    PreferencesPage::change_answered(&mut sessions, &on, &Err(not_saved));
    sessions.session_changed();
    assert_eq!(shown(&sessions), NodeState::Checked(true));

    assert!(sessions.retext(&Rc::new(Localizer::with_locale("de"))));
    assert_eq!(shown(&sessions), NodeState::Checked(true), "in German too");
}

#[test]
fn delete_asks_for_confirmation_and_rename_takes_the_new_name() {
    let page = page();
    let mut sessions = state(pro());
    assert_eq!(
        sessions
            .handle_event(&window_sessions::delete_id(&page, "work"), Edit::Press)
            .expect("a bound control"),
        [WindowSessionsEffect::Realize]
    );
    let confirm = node(
        sessions.tree(),
        &window_sessions::delete_confirm_id(&page, "work"),
    )
    .expect("the confirmation");
    assert_eq!(
        confirm.text,
        Some(
            TextRef::new(pro_ids::UI_WINDOW_SESSIONS_DELETE_CONFIRM)
                .arg("name", TextArg::Data("work".into()))
        )
    );
    assert_eq!(
        changes(
            sessions
                .handle_event(
                    &window_sessions::delete_confirm_id(&page, "work"),
                    Edit::Press
                )
                .expect("a bound control")
        ),
        [change(WindowSessionChange::Delete("work".into()))]
    );

    sessions
        .handle_event(&window_sessions::rename_id(&page, "writing"), Edit::Press)
        .expect("a bound control");
    let field = window_sessions::rename_field_id(&page, "writing");
    assert_eq!(
        node(sessions.tree(), &field).map(|n| n.state),
        Some(NodeState::Text("writing".into()))
    );
    let focus = PreferencesPage::focus_return;
    assert_eq!(focus(&sessions), Some(field.clone()), "the field is ready");
    sessions
        .handle_event(&field, Edit::Text("notes".into()))
        .expect("a bound control");
    assert_eq!(focus(&sessions), None, "typing keeps the focus where it is");
    assert_eq!(
        changes(
            sessions
                .handle_event(
                    &window_sessions::rename_confirm_id(&page, "writing"),
                    Edit::Press
                )
                .expect("a bound control")
        ),
        [change(WindowSessionChange::Rename {
            from: "writing".into(),
            to: "notes".into(),
        })]
    );
}

#[test]
fn a_refused_change_shows_why_until_the_next_one_succeeds() {
    let page = page();
    let mut sessions = state(pro());
    let save = change(WindowSessionChange::Save {
        name: "focus".into(),
        windows: vec![9],
        replace: false,
    });
    sessions.change_answered(
        &save,
        Err("a saved session named focus already exists".into()),
    );
    let failure = node(sessions.tree(), &window_sessions::failure_id(&page)).expect("the reason");
    assert_eq!(
        failure.text,
        Some(TextRef::verbatim(
            "a saved session named focus already exists"
        ))
    );
    sessions.change_answered(&save, Ok(()));
    assert!(node(sessions.tree(), &window_sessions::failure_id(&page)).is_none());
}

fn holds(node: &TreeNode, id: &NodeId) -> bool {
    node.children
        .iter()
        .any(|child| child.id == *id || holds(child, id))
}

/// The innermost node `is` accepts that holds `id`.
fn innermost<'t>(tree: &'t Tree, id: &NodeId, is: impl Fn(&TreeNode) -> bool) -> &'t TreeNode {
    tree.nodes()
        .filter(|n| is(n) && holds(n, id))
        .last()
        .unwrap_or_else(|| panic!("a node that holds {id:?}"))
}

#[test]
fn the_saved_sessions_sit_under_their_heading_and_the_name_field_has_its_title() {
    let tree = tree_of(&pro());
    let page = page();
    let titled_group = |n: &TreeNode| n.kind == NodeKind::Group && n.text.is_some();
    assert_eq!(
        innermost(&tree, &window_sessions::row_id(&page, "work"), titled_group).text,
        Some(TextRef::new(pro_ids::UI_WINDOW_SESSIONS_SAVED_HEADING)),
        "the saved sessions are a card under their own heading"
    );
    let mut s = state(pro());
    s.handle_event(&window_sessions::choose_id(&page), Edit::Press);
    let name_row = innermost(s.tree(), &window_sessions::name_field_id(&page), |n| {
        n.kind == NodeKind::ListRow
    });
    let name = TextRef::new(pro_ids::UI_WINDOW_SESSIONS_NAME);
    assert!(
        name_row
            .children
            .iter()
            .flat_map(|child| std::iter::once(child).chain(&child.children))
            .any(|n| n.kind == NodeKind::Info && n.text.as_ref() == Some(&name)),
        "the row of the name field shows the title Name, not only an accessible name"
    );
}

#[test]
fn a_refused_rename_keeps_the_typed_name_until_one_succeeds() {
    let page = page();
    let mut sessions = state(pro());
    sessions
        .handle_event(&window_sessions::rename_id(&page, "work"), Edit::Press)
        .expect("a bound control");
    let field = window_sessions::rename_field_id(&page, "work");
    sessions
        .handle_event(&field, Edit::Text("writing".into()))
        .expect("a bound control");
    let confirm = window_sessions::rename_confirm_id(&page, "work");
    let sent = changes(
        sessions
            .handle_event(&confirm, Edit::Press)
            .expect("a bound control"),
    );
    assert_eq!(sent.len(), 1);

    sessions.change_answered(&sent[0], Err("writing already exists".into()));

    assert_eq!(
        node(sessions.tree(), &field).map(|n| n.state),
        Some(NodeState::Text("writing".into()))
    );
    assert_eq!(
        node(sessions.tree(), &window_sessions::failure_id(&page)).and_then(|n| n.text),
        Some(TextRef::verbatim("writing already exists"))
    );
    assert_eq!(
        changes(
            sessions
                .handle_event(&confirm, Edit::Press)
                .expect("a bound control")
        ),
        sent,
        "the typed name can be sent again"
    );
    sessions.change_answered(&sent[0], Ok(()));
    assert!(node(sessions.tree(), &field).is_none());
}

/// Escape closes what a row has open, then goes to the window.
#[test]
fn escape_closes_the_rename_field_or_the_delete_confirmation_first() {
    let page = page();
    for (open, shown) in [
        (
            window_sessions::rename_id(&page, "work"),
            window_sessions::rename_field_id(&page, "work"),
        ),
        (
            window_sessions::delete_id(&page, "work"),
            window_sessions::delete_confirm_id(&page, "work"),
        ),
    ] {
        let mut sessions = state(pro());
        sessions
            .handle_event(&open, Edit::Press)
            .expect("a bound control");
        assert!(node(sessions.tree(), &shown).is_some());

        assert_eq!(sessions.handle_escape(), [PageEffect::Realize]);

        assert!(node(sessions.tree(), &shown).is_none());
        assert_eq!(sessions.handle_escape(), [PageEffect::PassEscape]);
    }
}

#[test]
fn working_set_sheet_and_shortcut_changes() {
    let mut s = state(pro());
    let p = page();
    s.handle_event(&window_sessions::choose_id(&p), Edit::Press);
    s.handle_event(
        &window_sessions::name_field_id(&p),
        Edit::Text("work".into()),
    );
    assert!(node(s.tree(), &window_sessions::pick_id(&p, 9)).is_some());
    assert_eq!(
        changes(
            s.handle_event(&window_sessions::save_id(&p), Edit::Press)
                .unwrap_or_default()
        ),
        [change(WindowSessionChange::Save {
            name: "work".into(),
            windows: vec![9],
            replace: true
        })]
    );
    let key = window_sessions::key_id(&p, "work");
    assert_eq!(
        changes(
            s.handle_event(&key, Edit::Text("<Control>F7".into()))
                .unwrap_or_default()
        ),
        [change(WindowSessionChange::Shortcut {
            name: "work".into(),
            keys: "<Control>F7".into()
        })]
    );
    assert!(
        changes(
            state(locked())
                .handle_event(&key, Edit::Text("<Control>F7".into()))
                .unwrap_or_default()
        )
        .is_empty()
    );
}

#[test]
fn working_set_offers_a_named_shortcut_and_describes_the_window_choice() {
    tessera_pro::i18n::register();
    registered();
    let tree = tree_of(&pro());
    let en = Localizer::with_locale("en");
    let choose = node(&tree, &window_sessions::choose_id(&page())).unwrap();
    assert!(choose.prominent);
    let help = node(&tree, &choose.described_by[0]).unwrap();
    assert_eq!(
        help.text.unwrap().resolve(&en),
        "Choose which windows go in the session."
    );
    for name in ["work", "writing"] {
        let recorder = node(&tree, &window_sessions::key_id(&page(), name)).unwrap();
        assert_eq!(recorder.shortcut_empty_text(&en), "Set shortcut");
        assert_eq!(
            recorder.accessible_name.unwrap().resolve(&en),
            format!("Set shortcut for {name}")
        );
    }
}

#[test]
fn working_set_no_selection_and_no_windows_disable_saving() {
    let p = page();
    let mut sessions = state(pro());
    sessions.handle_event(&window_sessions::choose_id(&p), Edit::Press);
    assert!(has_text(
        sessions.tree(),
        &TextRef::new(pro_ids::UI_WORKING_ONE)
    ));
    sessions.handle_event(&window_sessions::pick_id(&p, 9), Edit::Toggle(false));
    assert!(has_text(
        sessions.tree(),
        &TextRef::new(pro_ids::UI_WORKING_PICK)
    ));
    assert!(
        !node(sessions.tree(), &window_sessions::save_id(&p))
            .unwrap()
            .enabled
    );
    let mut empty = pro();
    set_page_state(&mut empty, SECTION, &WindowSessionsPaneModel::default());
    let tree = tree_of(&empty);
    assert!(has_text(&tree, &TextRef::new(pro_ids::UI_WORKING_WINDOWS)));
    assert!(has_text(&tree, &TextRef::new(pro_ids::UI_WORKING_NONE)));
    assert!(
        !node(&tree, &window_sessions::choose_id(&p))
            .unwrap()
            .enabled
    );
}

#[test]
fn working_set_shows_refused_keys_and_can_cancel_or_remove() {
    let mut model = pro();
    let mut data = pane();
    data.restoring = true;
    data.shortcuts.insert("work".into(), "<Control>F9".into());
    data.refused.push("work".into());
    set_page_state(&mut model, SECTION, &data);
    let mut s = state(model);
    assert!(has_text(
        s.tree(),
        &TextRef::new(pro_ids::UI_WORKING_REFUSED)
    ));
    assert_eq!(
        changes(
            s.handle_event(&window_sessions::cancel_id(&page()), Edit::Press)
                .unwrap_or_default()
        ),
        [change(WindowSessionChange::Cancel)]
    );
    assert_eq!(
        changes(
            s.handle_event(&window_sessions::remove_id(&page(), "work"), Edit::Press)
                .unwrap_or_default()
        ),
        [change(WindowSessionChange::Shortcut {
            name: "work".into(),
            keys: String::new()
        })]
    );
}

#[test]
fn a_refused_key_stands_on_a_line_of_its_own_under_the_controls() {
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
    use tessera_ui_test_support::test_support::TestTable;
    let mut model = pro();
    let mut data = pane();
    data.shortcuts.insert("work".into(), "<Control>F9".into());
    data.refused.push("work".into());
    set_page_state(&mut model, SECTION, &data);
    let tree = tree_of(&model);
    let refusal = TextRef::new(pro_ids::UI_WORKING_REFUSED);
    let refused = tree
        .nodes()
        .find(|node| node.text.as_ref() == Some(&refusal))
        .expect("the refusal is on the page");
    for width in [1120, 430] {
        let frames = solve(
            &tree,
            &TestTable,
            Viewport {
                size: Size { width, height: 780 },
                compact: width == 430,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, limit| Size {
                width: limit.min(90),
                height: 24,
            },
        );
        let rect = |id: NodeId| {
            let frame = frames.iter().find(|frame| frame.id == id);
            frame.expect("the node is laid out").rect
        };
        let below = rect(refused.id.clone()).y;
        for control in [
            window_sessions::key_id(&page(), "work"),
            window_sessions::remove_id(&page(), "work"),
        ] {
            let above = rect(control);
            assert!(
                below >= above.y + above.height,
                "{width} px: the refusal at {below} is not under {above:?}"
            );
        }
    }
}

#[test]
fn session_recorder_tracks_the_row_and_refuses_a_bare_key_before_submit() {
    let mut sessions = state(pro());
    let key = window_sessions::key_id(&page(), "work");
    let other = window_sessions::key_id(&page(), "writing");
    let active = |s: &WindowSessionsPageState| s.tree().get(&key).unwrap().recording;
    assert!(!active(&sessions));
    sessions.handle_event(&other, Edit::Toggle(true));
    sessions.handle_event(&key, Edit::Toggle(true));
    sessions.handle_event(&other, Edit::Toggle(false));
    assert!(active(&sessions));
    assert!(!sessions.tree().get(&other).unwrap().recording);
    let refused = tessera_ui::preferences::pages::recorder::modifier_hint(Default::default());
    assert!(changes(sessions.handle_event(&key, Edit::Text("a".into())).unwrap()).is_empty());
    assert!(has_text(sessions.tree(), &refused));
    assert!(active(&sessions));
    assert_eq!(sessions.handle_escape(), [PageEffect::Realize]);
    assert!(!active(&sessions));
    assert!(!has_text(sessions.tree(), &refused));
    assert_eq!(
        sessions.focus_return(),
        Some(key.clone()),
        "the focus stays in the row"
    );
    assert_eq!(sessions.handle_escape(), [PageEffect::PassEscape]);
    assert_eq!(sessions.focus_return(), None, "the next input replaces it");
    for leave in [false, true] {
        sessions.handle_event(&key, Edit::Toggle(true));
        assert!(active(&sessions));
        if leave {
            sessions.leave();
        } else {
            sessions.handle_event(&key, Edit::Toggle(false));
        }
        assert!(!active(&sessions));
    }
    sessions.handle_event(&key, Edit::Toggle(true));
    assert_eq!(
        changes(
            sessions
                .handle_event(&key, Edit::Text("<Control>F7".into()))
                .unwrap()
        ),
        [change(WindowSessionChange::Shortcut {
            name: "work".into(),
            keys: "<Control>F7".into()
        })]
    );
    assert!(!active(&sessions));
}

#[test]
fn bare_key_hint_names_the_session_modifiers() {
    use tessera_ui::preferences::ModifierNames::{Glyphs, Super, Win};
    for (names, expected) in [
        (Win, "Include Ctrl, Alt or Win in the combination."),
        (Super, "Include Ctrl, Alt or Super in the combination."),
        (Glyphs, "Include ⌃, ⌥ or ⌘ in the combination."),
    ] {
        let mut model = pro();
        model.general.terms.modifier_names = names;
        let mut sessions = state(model);
        let key = window_sessions::key_id(&page(), "work");
        sessions.handle_event(&key, Edit::Toggle(true));
        sessions.handle_event(&key, Edit::Text("a".into()));
        let note = sessions
            .tree()
            .get(&page().child("shortcut-refusal"))
            .unwrap();
        assert_eq!(
            note.text
                .as_ref()
                .unwrap()
                .resolve(&Localizer::with_locale("en")),
            expected
        );
    }
}

#[test]
fn session_save_requires_a_nonblank_name_even_with_a_window_selected() {
    let p = page();
    let mut sessions = state(pro());
    sessions
        .handle_event(&window_sessions::choose_id(&p), Edit::Press)
        .unwrap();
    for (text, enabled) in [("", false), (" work ", true), ("  ", false)] {
        sessions
            .handle_event(&window_sessions::name_field_id(&p), Edit::Text(text.into()))
            .unwrap();
        assert_eq!(
            node(sessions.tree(), &window_sessions::save_id(&p))
                .unwrap()
                .enabled,
            enabled
        );
    }
}

#[test]
fn saved_keys_precede_the_named_change_button_and_remove() {
    tessera_pro::i18n::register();
    registered();
    let mut model = pro();
    let mut data = pane();
    data.shortcuts.insert("work".into(), "<Control>F9".into());
    set_page_state(&mut model, SECTION, &data);
    let tree = tree_of(&model);
    let en = Localizer::with_locale("en");
    let row = node(&tree, &window_sessions::row_id(&page(), "work")).unwrap();
    let line = &row.children[0].children[2];
    let [keys, change, remove] = &line.children[..] else {
        panic!("keys, Change, Remove")
    };
    assert_eq!(
        keys.accessible_name.as_ref().unwrap().resolve(&en),
        "Ctrl+F9"
    );
    assert!(keys.children.iter().all(|part| part.decorative));
    assert_eq!(change.id, window_sessions::key_id(&page(), "work"));
    assert_eq!(change.kind, NodeKind::ShortcutRecorder);
    assert_eq!(change.state, NodeState::Text("<Control>F9".into()));
    assert!(change.shortcut_action);
    assert_eq!(change.description.as_ref().unwrap().resolve(&en), "Ctrl+F9");
    assert_eq!(change.shortcut_empty_text(&en), "Change");
    assert_eq!(
        change.accessible_name.as_ref().unwrap().resolve(&en),
        "Change shortcut for work"
    );
    assert_eq!(remove.text.as_ref().unwrap().resolve(&en), "Remove");
    let empty = node(&tree, &window_sessions::row_id(&page(), "writing")).unwrap();
    assert_eq!(empty.children[0].children[2].children.len(), 1);
}

#[test]
fn matched_profile_explains_that_the_conditions_hold_now() {
    tessera_pro::i18n::register();
    let en = Localizer::with_locale("en");
    assert_eq!(
        en.text_with_pairs("ui-profiles-reason", &[("reason", "matched".to_owned())]),
        "It is the first in the list with everything true now."
    );
}
