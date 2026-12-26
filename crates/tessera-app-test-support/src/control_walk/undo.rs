// SPDX-License-Identifier: GPL-3.0-or-later
//! What an undo takes back, and what it leaves alone.

use tessera_app::wiring::preferences_model;
use tessera_core::WorkspaceId;
use tessera_core::commands::Command;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::uniform_margins;
use tessera_ui::preferences::window_controller::WindowInput;

use super::{Bench, Desk, press_restore};
use crate::harness::execute_confirmed;

/// What an undo sends from workspace 1, after `pick` in workspace 0. With a layout for each
/// workspace, both hold the picked value.
pub fn undo_from_another_workspace(desk: Desk, pick: PreferencesChange) -> Vec<PreferencesChange> {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Layouts);
    let go = |b: &Bench, workspace| {
        execute_confirmed(
            &mut b.app.borrow_mut(),
            &running.shared,
            Command::SelectWorkspace(WorkspaceId::new(workspace)),
        );
    };
    if preferences_model(&b.app.borrow()).per_workspace_layouts {
        go(&b, 1);
        b.pick_elsewhere(pick.clone());
        go(&b, 0);
    }
    b.input(WindowInput::Submit(pick));
    b.settle();
    assert!(b.window.can_undo());
    go(&b, 1);
    b.sent.clear();
    b.input(WindowInput::Undo);
    b.sent.into_iter().map(|(change, _)| change).collect()
}

/// Whether the focus follows the mouse, and the size of the gap: after the first was changed, after
/// a change of the gap, or a restore of its page, that was saved and then failed to move the
/// windows, and after one undo. The last value is whether a notice still offered an undo.
pub fn undo_a_change_that_failed_once_saved(desk: Desk, restore: bool) -> ([(bool, u32); 3], bool) {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Spacing);
    let see = |b: &Bench| {
        let model = preferences_model(&b.app.borrow());
        (
            model.mouse.focus_follows_mouse,
            model.general.window_margin_size,
        )
    };
    b.input(WindowInput::Submit(
        PreferencesChange::SetFocusFollowsMouse(true),
    ));
    b.settle();
    let first = see(&b);
    let fault = &running.shared.faults.fail_geometry_connection;
    *fault.lock().unwrap() = true;
    b.sent.clear();
    if restore {
        assert!(press_restore(&mut b), "the page has something to restore");
    } else {
        let gap = PreferencesChange::SetMargins(uniform_margins(true, 47));
        b.input(WindowInput::Submit(gap));
    }
    *fault.lock().unwrap() = false;
    assert!(b.sent.iter().any(|(_, answer)| answer.is_err()));
    let second = see(&b);
    let offered = b.window.notices().toast();
    let offered = offered.is_some_and(|notice| !notice.children.is_empty());
    b.input(WindowInput::Undo);
    ([first, second, see(&b)], offered)
}

/// An editor can change the file before the session has received its reload.
pub fn undo_preserves_unread_edit(desk: Desk) {
    let running = desk.set_up();
    let mut b = Bench::open(&running, SectionId::Mouse);
    let edit = PreferencesChange::SetFocusFollowsMouse(true);
    b.input(WindowInput::Submit(edit));
    b.settle();
    assert!(b.window.can_undo());
    let external = "focus-follows-mouse: false\n# edited after the window saved\n";
    std::fs::write(&running.config, external).unwrap();
    b.sent.clear();
    b.input(WindowInput::Undo);
    assert!(b.sent.is_empty());
    assert_eq!(std::fs::read_to_string(&running.config).unwrap(), external);
}
