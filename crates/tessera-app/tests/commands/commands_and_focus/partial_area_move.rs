// SPDX-License-Identifier: GPL-3.0-or-later
//! A move of two windows from the Areas page when the window system refuses one of them: the
//! page, the session and the backend request of each window, joined as the application joins them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use tessera_app::wiring::{Input, open_windows_model, preferences_model, preferences_on_change};
use tessera_backend::WindowId;
use tessera_core::WorkspaceId;
use tessera_core::conciliation::RetryPolicy;
use tessera_i18n::{LocaleEnv, Localizer};
use tessera_settings::NotificationStyle;
use tessera_ui::notification::Notifier;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::areas;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::toolkit::component::{NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::session::Rig;

use super::common;
use super::open_windows_model::inspecting_two_windows;

fn node<'a>(tree: &'a Tree, id: &NodeId) -> &'a TreeNode {
    tree.get(id).unwrap_or_else(|| panic!("{id} is declared"))
}

/// The moves to a workspace the backend was asked for since the last call.
fn workspace_moves(shared: &common::Shared) -> Vec<String> {
    let mut log = shared.take();
    log.retain(|entry| entry.starts_with("workspace:"));
    log
}

#[test]
fn a_refused_window_stays_selected_and_the_undo_returns_only_the_moved_one() {
    let shared = Arc::new(common::Shared::default());
    let mut fx = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        common::CONFIG,
        None,
        Arc::clone(&shared),
        inspecting_two_windows(Arc::clone(&shared)),
        "en",
    );
    let clock = fx.manual_clock();
    let app = Rc::new(RefCell::new(fx.session));
    let notices = Rc::new(common::Recorder::default());
    let on_change = preferences_on_change(
        Rc::clone(&app),
        Rc::default(),
        Rc::new(RefCell::new(Notifier::with_strategies(
            NotificationStyle::Hud,
            notices.clone(),
            notices,
        ))),
        Rc::new(Cell::new("en")),
        LocaleEnv::default(),
    );
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = areas::page_id(&content);
    let read = Rc::clone(&app);
    let mut rig = Rig::new(
        AreasPageState::new(
            content,
            Box::new(move || {
                let app = read.borrow();
                (preferences_model(&app), open_windows_model(&app, false))
            }),
        ),
        on_change,
    );
    let select = |window: u64| {
        page.child("windows")
            .keyed("row", window.to_string())
            .child("says")
            .child("select")
    };
    rig.on_event(&select(1), Edit::Toggle(true));
    rig.on_event(&select(2), Edit::Toggle(true));
    let move_to = page.child("selection").child("move");
    let destination = node(rig.tree(), &move_to)
        .options
        .iter()
        .position(|option| option.key == "1")
        .expect("the second area is offered");
    let area = preferences_model(&app.borrow()).workspace_layout_rows[1]
        .name
        .clone();
    *shared.faults.fail_workspace_move.lock().unwrap() = Some(WindowId::new(2));
    shared.take();

    rig.on_event(&move_to, Edit::Choice(destination));

    assert_eq!(
        workspace_moves(&shared),
        ["workspace:1:1", "workspace:2:1"],
        "each selected window is asked for once"
    );
    let refusals = rig.refusals();
    let [refusal] = refusals.as_slice() else {
        panic!("only the move of window 2 is refused: {refusals:?}");
    };
    let toast = page.keyed("toast", "moved");
    assert_eq!(
        node(rig.tree(), &toast)
            .text
            .as_ref()
            .expect("the move is announced")
            .resolve(&Localizer::with_locale("en")),
        format!(
            "1 window moved to {area}. 1 could not be moved and stays selected. Reason: {}",
            refusal.message()
        )
    );
    assert_eq!(
        node(rig.tree(), &select(2)).state,
        NodeState::Checked(true),
        "the refused window is still in the list and selected"
    );
    assert!(
        rig.tree().get(&select(1)).is_none(),
        "the moved window left the area shown"
    );

    // The window system now reports what it did: window 1 moved, window 2 did not.
    let mut desktop = common::snapshot();
    desktop.workspace = WorkspaceId::new(1);
    desktop.windows[0].membership = WorkspaceId::new(1).into();
    *shared.inventory.lock().unwrap() = Some(desktop);
    // It would accept a second request, and the time for one passes.
    *shared.faults.fail_workspace_move.lock().unwrap() = None;
    clock.advance(RetryPolicy::default().settle_timeout);
    app.borrow_mut()
        .handle(Input::Tick)
        .result
        .map(drop)
        .unwrap();
    rig.session_changed();
    assert!(
        workspace_moves(&shared).is_empty(),
        "the refused move is not sent again"
    );
    assert_eq!(
        node(rig.tree(), &select(2)).state,
        NodeState::Checked(true),
        "the refused window stays in the list and selected"
    );

    rig.on_event(&toast.child("action"), Edit::Press);

    assert_eq!(
        workspace_moves(&shared),
        ["workspace:1:0"],
        "the undo returns the moved window and leaves the refused one alone"
    );
    assert!(
        rig.tree().get(&toast).is_none(),
        "an undo that lost no window reports nothing"
    );
    assert_eq!(
        node(rig.tree(), &select(1)).state,
        NodeState::Checked(false),
        "the window is back in the area shown"
    );
    assert_eq!(node(rig.tree(), &select(2)).state, NodeState::Checked(true));
}
