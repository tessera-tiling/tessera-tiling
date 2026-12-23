// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the "Areas and windows" page: every neutral event the page takes, the tree it
//! answers with and what it asks the session for.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas;
use tessera_ui::preferences::pages::areas_state::{AreasPageState, AreasRequest};
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::{
    ChangeFailure, OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel,
    WindowPlacement, WorkspaceLayoutRow, layout_entry,
};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

/// Every change the session was asked for, in order.
type Asked = Rc<RefCell<Vec<PreferencesChange>>>;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn page_id() -> NodeId {
    areas::page_id(&content())
}

fn row(app: &str, window: u64, area: u32, output: Option<u32>, floating: bool) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: Some(format!("{app} window")),
        placement: Some(WindowPlacement {
            output,
            state: if floating {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.follow_space_thrown_windows = false;
    model.workspace_layout_rows = [(0, "Work"), (1, "Dev")]
        .map(|(workspace, name)| WorkspaceLayoutRow {
            workspace,
            name: name.to_owned(),
            layout: model.selected_layout,
        })
        .to_vec();
    model.active_workspace = 0;
    model
}

fn rows() -> Vec<OpenWindowRow> {
    vec![
        row("Firefox", 10, 0, Some(7), false),
        row("Terminal", 11, 0, Some(9), false),
        row("Editor", 12, 1, Some(7), true),
    ]
}

/// A page over `model` and `rows` whose session takes every change, with the log of what it
/// was asked for.
fn page(model: PreferencesModel, rows: Vec<OpenWindowRow>) -> (Rig<AreasPageState>, Asked) {
    page_refusing(model, rows, None)
}

/// The same page, with a session that refuses every change when `refusal` names a reason.
fn page_refusing(
    model: PreferencesModel,
    rows: Vec<OpenWindowRow>,
    refusal: Option<&'static str>,
) -> (Rig<AreasPageState>, Asked) {
    let asked: Asked = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&asked);
    let snapshot = model.clone();
    let state = AreasPageState::new(
        content(),
        Box::new(move || (snapshot.clone(), OpenWindows::Listed(rows.clone()))),
    );
    let state = Rig::new(state, move |change| {
        log.borrow_mut().push(change);
        match refusal {
            Some(reason) => Err(ChangeFailure::Rejected(reason.to_owned())),
            None => Ok(()),
        }
    });
    (state, asked)
}

fn node<'a>(tree: &'a Tree, id: &NodeId) -> &'a TreeNode {
    tree.get(id).unwrap_or_else(|| panic!("{id} is declared"))
}

fn missing(tree: &Tree, id: &NodeId) -> bool {
    tree.get(id).is_none()
}

fn listed(tree: &Tree) -> Vec<String> {
    node(tree, &page_id().child("windows"))
        .children
        .iter()
        .filter(|row| row.kind == NodeKind::ListRow)
        .filter_map(|row| row.id.key("row").map(str::to_owned))
        .collect()
}

fn row_id(window: u64) -> NodeId {
    page_id().child("windows").keyed("row", window.to_string())
}

fn card_id(area: u32) -> NodeId {
    page_id().child("board").keyed("card", area.to_string())
}

/// The index of the option of `node` whose domain key is `key`.
fn option(tree: &Tree, id: &NodeId, key: &str) -> usize {
    node(tree, id)
        .options
        .iter()
        .position(|option| option.key == key)
        .unwrap_or_else(|| panic!("{id} offers {key}"))
}

#[test]
fn a_window_is_selected_through_its_row_and_the_bar_follows_the_selection() {
    let (mut state, asked) = page(model(), rows());

    state.on_event(
        &row_id(10).child("says").child("select"),
        Edit::Toggle(true),
    );

    assert_eq!(
        node(state.tree(), &row_id(10).child("says").child("select")).state,
        NodeState::Checked(true)
    );
    let bar = page_id().child("selection");
    assert_eq!(
        node(state.tree(), &bar.child("count"))
            .text
            .as_ref()
            .expect("the bar counts the selection")
            .id,
        "ui-areas-selected"
    );

    state.on_event(&bar.child("clear"), Edit::Press);

    assert!(
        missing(state.tree(), &bar),
        "the bar goes with the selection"
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_row_moves_its_window_and_the_undo_puts_it_back() {
    let (mut state, asked) = page(model(), rows());
    let move_to = row_id(10).child("controls").child("move");
    let to = option(state.tree(), &move_to, "1");

    state.on_event(&move_to, Edit::Choice(to));

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::MoveWindowToArea {
            window: tessera_core::layout::WindowId::new(10),
            area: 1
        }]
    );
    let toast = page_id().keyed("toast", "moved");
    assert_eq!(
        node(state.tree(), &toast)
            .text
            .as_ref()
            .expect("the move is announced")
            .id,
        "ui-areas-moved"
    );

    state.on_event(&toast.child("action"), Edit::Press);

    assert_eq!(
        asked.borrow()[1],
        PreferencesChange::MoveWindowToArea {
            window: tessera_core::layout::WindowId::new(10),
            area: 0
        }
    );
    assert!(
        missing(state.tree(), &toast),
        "an undo that lost nothing reports nothing"
    );
}

#[test]
fn a_refused_move_says_why() {
    let reason = "this monitor shows the same windows on every workspace";
    let (mut state, _) = page_refusing(model(), rows(), Some(reason));
    let move_to = row_id(10).child("controls").child("move");
    let to = option(state.tree(), &move_to, "1");

    state.on_event(&move_to, Edit::Choice(to));

    let toast = node(state.tree(), &page_id().keyed("toast", "moved"));
    let text = toast.text.as_ref().expect("the refusal is announced");
    assert_eq!(
        text.resolve(&Localizer::with_locale("en")),
        format!("The window could not be moved to Dev and stays selected. Reason: {reason}")
    );
}

/// A move takes its row away: the focus goes to the Undo of its notice. The undo takes that
/// button away: the focus goes to the pop-up of the window put back. The next input leaves the
/// focus where it is.
#[test]
fn a_move_and_its_undo_hand_the_focus_to_what_stays() {
    let (mut state, _) = page(model(), rows());
    let move_to = row_id(10).child("controls").child("move");
    let undo = page_id().keyed("toast", "moved").child("action");
    let to = option(state.tree(), &move_to, "1");
    state.focused(&move_to);
    state.on_event(&move_to, Edit::Choice(to));
    assert!(!listed(state.tree()).contains(&"10".to_owned()));
    assert_eq!(state.focus_return(), Some(&undo));

    state.on_event(&undo, Edit::Press);

    assert!(listed(state.tree()).contains(&"10".to_owned()));
    assert_eq!(state.focus_return(), Some(&move_to));
    state.on_event(
        &page_id().child("head").child("search"),
        Edit::Text("Fire".into()),
    );
    assert_eq!(state.focus_return(), None);
}

#[test]
fn a_move_leaves_the_focus_on_a_control_that_stays() {
    let (mut state, _) = page(model(), rows());
    let move_to = row_id(10).child("controls").child("move");
    let kept = row_id(11).child("controls").child("move");
    let to = option(state.tree(), &move_to, "1");
    state.focused(&kept);
    state.on_event(&move_to, Edit::Choice(to));
    assert!(!listed(state.tree()).contains(&"10".to_owned()));
    assert!(listed(state.tree()).contains(&"11".to_owned()));
    assert_eq!(state.focus_return(), None);
}

#[test]
fn a_move_notice_expires_without_undoing_the_move() {
    let (mut state, asked) = page(model(), rows());
    let move_to = row_id(10).child("controls").child("move");
    let to = option(state.tree(), &move_to, "1");
    state.on_event(&move_to, Edit::Choice(to));
    let toast = page_id().keyed("toast", "moved");
    assert_eq!(
        tessera_ui::preferences::pages::notices::lifetime(node(state.tree(), &toast)),
        std::time::Duration::from_secs(9)
    );
    state.expire_toast();
    assert!(missing(state.tree(), &toast));
    state.on_event(&toast.child("action"), Edit::Press);
    assert_eq!(asked.borrow().len(), 1);
}

/// With "follow" on, the page shows the monitor a window went to, and the undo shows again the
/// one it showed; off, it stays where it was.
#[test]
fn a_followed_move_shows_the_destination_and_the_undo_shows_the_card_again() {
    for follow in [true, false] {
        let mut model = model();
        model.monitor_move_targets = vec![(7, "Left".to_owned()), (9, "Right".to_owned())];
        model
            .general
            .unavailable
            .insert("workspaces.assignments".into(), "Cannot move".into());
        model.general.follow_space_thrown_windows = follow;
        let (mut state, _) = page(model, rows());
        assert_eq!(
            listed(state.tree()),
            ["10", "12"],
            "the first monitor opens"
        );
        let move_to = row_id(10).child("controls").child("move");
        let to = option(state.tree(), &move_to, "9");

        state.on_event(&move_to, Edit::Choice(to));

        let shown = if follow { "9" } else { "7" };
        assert_eq!(
            node(state.tree(), &card_id(shown.parse().expect("a card"))).state,
            NodeState::Checked(true),
            "follow {follow}: card {shown} is shown"
        );
        let expected: &[&str] = if follow { &["10", "11"] } else { &["12"] };
        assert_eq!(listed(state.tree()), expected, "follow {follow}");

        state.on_event(
            &page_id().keyed("toast", "moved").child("action"),
            Edit::Press,
        );

        assert_eq!(
            node(state.tree(), &card_id(7)).state,
            NodeState::Checked(true),
            "follow {follow}: the undo shows the first card again"
        );
        assert_eq!(listed(state.tree()), ["10", "12"], "follow {follow}");
    }
}

#[test]
fn the_bar_moves_every_selected_window() {
    let (mut state, asked) = page(model(), rows());
    state.on_event(
        &row_id(10).child("says").child("select"),
        Edit::Toggle(true),
    );
    state.on_event(
        &row_id(11).child("says").child("select"),
        Edit::Toggle(true),
    );
    let move_to = page_id().child("selection").child("move");
    let to = option(state.tree(), &move_to, "1");

    state.on_event(&move_to, Edit::Choice(to));

    assert_eq!(
        *asked.borrow(),
        [
            PreferencesChange::MoveWindowToArea {
                window: tessera_core::layout::WindowId::new(10),
                area: 1
            },
            PreferencesChange::MoveWindowToArea {
                window: tessera_core::layout::WindowId::new(11),
                area: 1
            },
        ]
    );
    assert!(
        missing(state.tree(), &page_id().child("selection")),
        "the moved windows leave the selection"
    );
}

#[test]
fn a_card_chooses_the_windows_the_list_shows_and_no_chip_filters_beside_it() {
    let (mut state, _) = page(model(), rows());
    assert_eq!(listed(state.tree()), ["10", "11"]);

    state.on_event(&card_id(1), Edit::Press);

    assert_eq!(listed(state.tree()), ["12"]);
    assert_eq!(
        node(state.tree(), &card_id(1)).state,
        NodeState::Checked(true)
    );
    assert!(
        missing(state.tree(), &page_id().child("filter")),
        "the filter is by card and by search only"
    );
}

#[test]
fn a_monitor_scope_narrows_the_board_and_the_list() {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".to_owned()), (9, "Right".to_owned())];
    let (mut state, asked) = page(model, rows());
    let scope = page_id().child("monitors").child("monitor-scope");
    assert_eq!(listed(state.tree()), ["10"], "the first monitor opens");

    state.on_event(&scope.keyed("monitor", "9"), Edit::Toggle(true));
    assert_eq!(
        listed(state.tree()),
        ["10"],
        "a toggle is not the chip input"
    );

    state.on_event(&scope.keyed("monitor", "9"), Edit::Press);
    assert_eq!(listed(state.tree()), ["11"]);
    assert_eq!(
        node(state.tree(), &scope.keyed("monitor", "9")).state,
        NodeState::Checked(true)
    );
    assert_eq!(
        node(state.tree(), &scope.keyed("monitor", "7")).state,
        NodeState::Checked(false)
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_card_writes_the_layout_of_its_area() {
    let (mut state, asked) = page(model(), rows());
    let choice = card_id(0).child("layout");
    let wide = option(state.tree(), &choice, layout_entry(LayoutId::Wide).action);

    state.on_event(&choice, Edit::Choice(wide));

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Wide
        }]
    );
}

#[test]
fn a_monitor_card_writes_the_layout_of_its_monitor() {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".to_owned()), (9, "Right".to_owned())];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    let (mut state, asked) = page(model, rows());
    let choice = card_id(7).child("layout");
    let wide = option(state.tree(), &choice, layout_entry(LayoutId::Wide).action);

    state.on_event(&choice, Edit::Choice(wide));

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "Left".to_owned(),
            layout: LayoutId::Wide
        }]
    );
}

#[test]
fn a_refused_layout_comes_back_as_the_failure_of_the_session() {
    let (mut state, _) = page_refusing(model(), rows(), Some("no"));
    let choice = card_id(0).child("layout");
    let wide = option(state.tree(), &choice, layout_entry(LayoutId::Wide).action);

    state.on_event(&choice, Edit::Choice(wide));

    assert_eq!(state.refusals(), [ChangeFailure::Rejected("no".to_owned())]);
}

#[test]
fn a_search_keystroke_narrows_the_list_and_stays_in_the_field() {
    let (mut state, _) = page(model(), rows());
    let search = page_id().child("head").child("search");

    state.on_event(&search, Edit::Text("term".to_owned()));

    assert_eq!(listed(state.tree()), ["11"]);
    assert_eq!(
        node(state.tree(), &search).state,
        NodeState::Text("term".to_owned())
    );
}

#[test]
fn a_row_asks_for_the_rule_editor_of_its_application() {
    let (mut state, asked) = page(model(), rows());

    let request = state.on_event(&row_id(10).child("controls").child("rule"), Edit::Press);

    assert!(
        request.contains(&PageEffect::Areas(AreasRequest::CreateRule {
            app: "Firefox".to_owned(),
            title: "Firefox window".to_owned()
        }))
    );
    assert!(asked.borrow().is_empty());
}

#[test]
fn an_untitled_window_asks_for_the_rule_editor_with_an_empty_title() {
    let mut untitled = row("Firefox", 10, 0, Some(7), false);
    untitled.title = None;
    let (mut state, _) = page(model(), vec![untitled]);

    let request = state.on_event(&row_id(10).child("controls").child("rule"), Edit::Press);

    assert!(
        request.contains(&PageEffect::Areas(AreasRequest::CreateRule {
            app: "Firefox".to_owned(),
            title: String::new()
        }))
    );
}

fn follow_switch(control: &str) -> NodeId {
    page_id()
        .child("on-move")
        .child("card")
        .keyed("row", control)
        .child("control")
}

/// In the narrow window the switch stays at the end of its row and the text wraps beside it.
#[test]
fn the_follow_rows_keep_their_switch_beside_the_text_when_narrow() {
    let (state, _) = page(model(), rows());
    let row = page_id()
        .child("on-move")
        .child("card")
        .keyed("row", "workspaces.follow-thrown");
    let layout = &state.tree().get(&row).expect("the follow row").layout;

    assert_eq!(layout.compact, tessera_ui::toolkit::layout::Compact::Keep);
}

/// The rows stand in a card that adds no padding to theirs, as those of the settings pages do.
#[test]
fn the_follow_rows_fill_a_flush_card_and_a_line_parts_them() {
    let (state, _) = page(model(), rows());
    let card = node(state.tree(), &page_id().child("on-move").child("card"));
    let rows: Vec<_> = card
        .children
        .iter()
        .map(|row| (row.look, row.layout.divider))
        .collect();

    assert!(card.layout.flush && card.layout.pad.is_none());
    assert_eq!(rows, [(Look::FormRow, false), (Look::FormRow, true)]);
}

#[test]
fn the_follow_switch_asks_the_session_for_its_own_change() {
    let (mut state, asked) = page(model(), rows());

    state.on_event(
        &follow_switch("workspaces.follow-thrown"),
        Edit::Toggle(true),
    );
    state.on_event(&follow_switch("workspaces.follow-thrown"), Edit::Press);

    assert_eq!(
        *asked.borrow(),
        [PreferencesChange::SetFollowSpaceThrownWindows(true)]
    );
}

#[test]
fn the_monitor_return_switch_asks_the_session_for_its_own_change() {
    let (mut state, asked) = page(model(), rows());
    let switch = page_id()
        .child("monitor-return")
        .child("card")
        .keyed("row", "session.return-monitor")
        .child("control");
    let on = node(state.tree(), &switch).state == NodeState::Checked(true);

    state.on_event(&switch, Edit::Toggle(!on));

    assert_eq!(*asked.borrow(), [PreferencesChange::SetReturnMonitor(!on)]);
}

#[test]
fn a_follow_switch_set_to_the_value_it_shows_asks_for_nothing() {
    // A toolkit that writes the value the tree shows back to a switch reports it once more
    // (the switch the tree set back after a refusal): that is no change of the user's.
    let (mut state, asked) = page(model(), rows());
    let switch = follow_switch("workspaces.follow-thrown");
    let shown = state
        .tree()
        .get(&switch)
        .expect("the follow switch")
        .state
        .clone();
    assert_eq!(shown, NodeState::Checked(false));

    state.on_event(&switch, Edit::Toggle(false));

    assert!(asked.borrow().is_empty());
}

#[test]
fn the_page_declares_no_switch_to_follow_monitors_and_asks_nothing_for_one() {
    // As janelas só trocam de monitor: a página não declara o grupo "Ao mover", então um
    // interruptor para os monitores é um nó desconhecido.
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".to_owned()), (9, "Right".to_owned())];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    let (mut state, asked) = page(model, rows());

    state.on_event(&follow_switch("session.follow-monitor"), Edit::Toggle(true));

    assert!(missing(
        state.tree(),
        &follow_switch("session.follow-monitor")
    ));
    assert!(missing(state.tree(), &page_id().child("on-move")));
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_refused_follow_comes_back_as_the_failure_of_the_session() {
    let (mut state, _) = page_refusing(model(), rows(), Some("error-ui-session-refused"));

    state.on_event(
        &follow_switch("workspaces.follow-thrown"),
        Edit::Toggle(true),
    );
    let failure = state.refusals().pop().expect("the session refused");

    assert_eq!(
        failure,
        ChangeFailure::Rejected("error-ui-session-refused".to_owned())
    );

    assert_eq!(
        state
            .tree()
            .get(&follow_switch("workspaces.follow-thrown"))
            .expect("the follow switch is still on the page")
            .state,
        NodeState::Checked(false),
        "the tree keeps the value the session still has"
    );
}
