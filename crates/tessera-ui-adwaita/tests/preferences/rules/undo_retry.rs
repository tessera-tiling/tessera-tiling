// SPDX-License-Identifier: GPL-3.0-or-later
//! The removal of a rule, its Undo and the retry the window offers after a write that failed:
//! each change reaches the session once and the page lists what the session holds. A failed
//! write is a "not saved" notice with a Retry in the feedback band of the window.

use super::*;

/// What the page shows once the session has written (or not) the change: the sentences of the
/// rules it lists.
fn listed(page: &gtk4::Widget, part: &str) -> bool {
    texts(page).iter().any(|text| text.contains(part))
}

/// The window of `look` with an unwritable session over the rules the retry tests use.
fn unwritable(
    tag: &str,
    style: &str,
    look: &Rc<dyn GtkLook>,
    floating: Vec<FloatingBundle>,
    areas: Vec<WorkspaceAssignmentRow>,
) -> (Live, gtk4::Widget) {
    let (live, page) = live(tag, style, look, floating, areas);
    live.unwritable.set(true);
    (live, page)
}

/// A removal that could not be written leaves the rule listed and the feedback band offers Retry;
/// once the write works, the retry removes the floating rule once and the removal can be undone.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_retry_that_removes_a_floating_rule_takes_it_off_the_list() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = unwritable(
                "retry-remove-floating",
                style,
                &look,
                vec![bundle("firefox", &[]), bundle("mail", &[])],
                vec![],
            );

            rule_row_button(&page, "Mail", &en("ui-rules-remove")).emit_clicked();
            settle();
            assert_listed(&page, 2, &format!("{style}: the failed write keeps it"));
            assert!(live.open.changes.borrow().is_empty(), "{style}");

            live.unwritable.set(false);
            support::press_retry(live.open.window.upcast_ref());
            settle();

            assert!(
                matches!(
                    live.open.changes.borrow().as_slice(),
                    [PreferencesChange::RemoveFloatingRule { index: 1 }]
                ),
                "{style}: the retry removed the rule once: {:?}",
                live.open.changes.borrow()
            );
            assert_listed(&page, 1, &format!("{style}: the list lost the rule"));
            assert!(
                undo(&live.open.window).is_some(),
                "{style}: the removal the retry saved can be taken back"
            );
        }
    });
}

/// The same for a rule that opens windows on a workspace.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_retry_that_removes_a_workspace_rule_takes_it_off_the_list() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = unwritable(
                "retry-remove-workspace",
                style,
                &look,
                vec![bundle("firefox", &[])],
                vec![assignment("slack", &[], 1), assignment("mail", &[], 0)],
            );

            rule_row_button(&page, "Slack", &en("ui-rules-remove")).emit_clicked();
            settle();
            assert_listed(&page, 3, &format!("{style}: the failed write keeps it"));

            live.unwritable.set(false);
            support::press_retry(live.open.window.upcast_ref());
            settle();

            assert!(
                matches!(
                    live.open.changes.borrow().as_slice(),
                    [PreferencesChange::RemoveWorkspaceAssignment { index: 0 }]
                ),
                "{style}: {:?}",
                live.open.changes.borrow()
            );
            assert_listed(&page, 2, &format!("{style}: the list lost the rule"));
            assert!(!listed(&page, "Slack"), "{style}: Slack is gone");
            assert!(undo(&live.open.window).is_some(), "{style}");
        }
    });
}

/// An Undo that could not be written is kept for another try, and the retry puts the rule back,
/// the floating one and the workspace one alike, once each.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_retry_that_undoes_a_removal_puts_the_rule_back_on_the_list() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = live(
                "retry-undo",
                style,
                &look,
                vec![bundle("firefox", &[]), bundle("mail", &[])],
                vec![assignment("slack", &[], 1)],
            );
            let window = &live.open.window;

            rule_row_button(&page, "Mail", &en("ui-rules-remove")).emit_clicked();
            settle();
            let take_back = wait_for_undo(window);
            live.unwritable.set(true);
            take_back.emit_clicked();
            settle();
            assert_listed(&page, 2, &format!("{style}: the failed undo lists nothing"));
            // The kept Undo is mapped on the compositor's next frame, not by `settle()`.
            assert!(
                support::wait_until(|| undo(window).is_some()),
                "{style}: the undo is kept for another try"
            );

            live.unwritable.set(false);
            support::press_retry(window.upcast_ref());
            settle();
            assert!(
                matches!(
                    live.open.changes.borrow().last(),
                    Some(PreferencesChange::RestoreFloatingRule { .. })
                ),
                "{style}: {:?}",
                live.open.changes.borrow()
            );
            assert_listed(&page, 3, &format!("{style}: the rule is listed again"));

            rule_row_button(&page, "Slack", &en("ui-rules-remove")).emit_clicked();
            settle();
            let take_back = wait_for_undo(window);
            live.unwritable.set(true);
            take_back.emit_clicked();
            settle();
            assert_listed(&page, 2, style);
            live.unwritable.set(false);
            support::press_retry(window.upcast_ref());
            settle();
            assert!(
                matches!(
                    live.open.changes.borrow().last(),
                    Some(PreferencesChange::RestoreWorkspaceAssignment { index: 0, .. })
                ),
                "{style}: {:?}",
                live.open.changes.borrow()
            );
            assert_listed(
                &page,
                3,
                &format!("{style}: the assignment is listed again"),
            );
        }
    });
}

/// A title the session could not write leaves the row as it was; the retry shows the title it
/// saved, for a floating and for a workspace rule.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_retry_that_saves_a_title_shows_the_new_title() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = unwritable(
                "retry-title",
                style,
                &look,
                vec![bundle(
                    "mail",
                    &[
                        literal_title_pattern("Inbox"),
                        literal_title_pattern("Sent"),
                    ],
                )],
                vec![assignment("editor", &[exact_title_pattern("notes")], 1)],
            );
            let window = &live.open.window;

            edit_title(window, &page, "Sent", "Drafts");
            assert!(
                listed(&page, "Sent"),
                "{style}: the failed write keeps the old title"
            );

            live.unwritable.set(false);
            support::press_retry(window.upcast_ref());
            settle();
            assert!(
                listed(&page, "Drafts"),
                "{style}: the retry shows the title it saved"
            );
            assert_eq!(live.open.changes.borrow().len(), 1, "{style}: written once");

            live.unwritable.set(true);
            edit_title(window, &page, "notes", "todo");
            assert!(listed(&page, "notes"), "{style}");
            live.unwritable.set(false);
            support::press_retry(window.upcast_ref());
            settle();
            assert!(listed(&page, "todo"), "{style}");
        }
    });
}
