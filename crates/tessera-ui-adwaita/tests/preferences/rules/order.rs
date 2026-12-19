// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The rules of the workspace list in the order the page lists them, by the application each
/// Edit button names (a look draws the sentence itself in its own parts).
fn order(page: &gtk4::Widget) -> Vec<String> {
    let prefix = support::en_with("ui-rules-edit-for", &[("app", "")]);
    let list = support::find_named(page, "rules.area-order").expect("the list of workspace rules");
    let shown = std::cell::RefCell::new(Vec::new());
    support::find_widget(&list, &|widget| {
        if widget.downcast_ref::<gtk4::Button>().is_some()
            && let Some(app) =
                name_of(widget).and_then(|name| name.strip_prefix(&prefix).map(str::to_owned))
        {
            shown.borrow_mut().push(app);
        }
        false
    });
    shown.into_inner()
}

/// Moving a rule later sends one change and the page lists the rules in the new order.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn moving_a_rule_later_sends_its_change() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = live(
                "move",
                style,
                &look,
                vec![],
                vec![assignment("slack", &[], 1), assignment("mail", &[], 0)],
            );

            rule_row_move(&page, "Slack", true).emit_clicked();
            settle();

            assert!(
                matches!(
                    live.open.changes.borrow().as_slice(),
                    [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
                ),
                "{style}: {:?}",
                live.open.changes.borrow()
            );
            let shown = order(&page);
            assert!(
                shown[0].contains("Mail") && shown[1].contains("Slack"),
                "{style}: {shown:?}"
            );
        }
    });
}

/// A move the session refuses leaves the order as it was and says so in the feedback band.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_move_leaves_the_order_and_says_so() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let refusal = ChangeFailure::Rejected("the session refused".to_owned());
            let open = OpenPreferences::builder(look)
                .id(&format!("rules.order.refused.{style}"))
                .model(|model| {
                    model.floating.applications.clear();
                    model.workspace_assignment_rows =
                        vec![assignment("slack", &[], 1), assignment("mail", &[], 0)];
                })
                .refusing(refusal)
                .open();
            let stack = support::section_stack(open.window.upcast_ref());
            stack.set_visible_child_name(SectionId::Rules.id());
            let page = stack
                .child_by_name(SectionId::Rules.id())
                .expect("the Rules page");
            assert!(
                support::wait_until(|| {
                    open.window.is_active() && stack.is_mapped() && page.is_mapped()
                }),
                "{style}: the Rules page is mapped (active={}, stack={}, page={})",
                open.window.is_active(),
                stack.is_mapped(),
                page.is_mapped()
            );
            settle();
            let before = order(&page);

            rule_row_move(&page, "Slack", true).emit_clicked();
            settle();

            assert!(
                wait_for_feedback(&open.window, "the session refused"),
                "{style}: the feedback band says why: {:?}",
                feedback(&open.window)
            );
            assert_eq!(order(&page), before, "{style}: the order did not change");
        }
    });
}
