// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A title the session refuses leaves the row as it was and the feedback band says why.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_title_edit_leaves_the_row_as_it_was() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let refusal = ChangeFailure::Rejected("the session refused".to_owned());
            let (open, page) = open(style, look, true, Some(refusal));

            edit_title(&open.window, &page, "Inbox", "todo");

            assert!(
                wait_for_feedback(&open.window, "the session refused"),
                "{style}: the feedback band says why: {:?}",
                feedback(&open.window)
            );
            let row = rule_row(&page, "Docs");
            assert!(
                texts(row.upcast_ref())
                    .iter()
                    .any(|text| text.contains("Inbox")),
                "{style}: the row keeps its title: {:?}",
                texts(row.upcast_ref())
            );
        }
    });
}

/// A title the session accepts shows on the row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_accepted_title_edit_shows_the_new_title() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = live(
                "edit",
                style,
                &look,
                vec![bundle("docs", &[literal_title_pattern("Inbox")])],
                vec![],
            );

            edit_title(&live.open.window, &page, "Inbox", "todo");

            assert!(
                support::wait_until(|| texts(&page).iter().any(|text| text.contains("todo"))),
                "{style}: {:?}",
                texts(&page)
            );
        }
    });
}
