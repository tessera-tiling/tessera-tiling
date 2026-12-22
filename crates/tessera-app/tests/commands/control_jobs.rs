// SPDX-License-Identifier: GPL-3.0-or-later
//! A control job is checked against the live grants when the session runs it:
//! a mutation runs only with a grant the session still permits, and the check
//! is the one the listener hands in, never one the job carries.

use std::cell::RefCell;
use std::time::Instant;

use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::preferences_model;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{CONFIG, fixture_with, snapshot};
use tessera_control::{CONFIRM_DEADLINE, Request, Response};
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_core::mcp::{Outcome, RejectCode};
use tokio::sync::oneshot;

fn run(grant: Option<&'static str>, permits: &dyn Fn(&str) -> bool) -> Response {
    run_request(Request::Mutate(Command::FocusMain), grant, permits)
}

fn run_request(
    request: Request,
    grant: Option<&'static str>,
    permits: &dyn Fn(&str) -> bool,
) -> Response {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        &mut fx.session,
        permits,
        ControlJob {
            request,
            grant,
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    receiver.try_recv().unwrap_or(Response::Unavailable)
}

fn denied(response: &Response) -> bool {
    matches!(
        response,
        Response::Mutation(
            Outcome::Rejected {
                code: RejectCode::PolicyDenied,
                ..
            },
            _
        )
    )
}

#[test]
fn a_mutation_without_a_grant_is_refused_whatever_the_grants_permit() {
    assert!(denied(&run(None, &|_| true)));
}

#[test]
fn a_mutation_is_checked_against_the_live_grants_by_its_grant_name() {
    let asked = RefCell::new(Vec::new());
    let response = run(Some("focus_main"), &|name| {
        asked.borrow_mut().push(name.to_owned());
        false
    });
    assert!(denied(&response));
    assert_eq!(asked.into_inner(), vec!["focus_main".to_owned()]);
}

#[test]
fn a_mutation_with_a_permitted_grant_runs() {
    assert!(!denied(
        &run(Some("focus_main"), &|name| name == "focus_main")
    ));
}

#[rstest::rstest]
#[case::batch_alone(&["apply_batch"], true)]
#[case::one_tool_of_the_batch(&["apply_batch", "focus_main"], true)]
#[case::every_tool_of_the_batch(&["apply_batch", "focus_main", "select_layout"], false)]
fn a_batch_runs_only_with_a_live_grant_for_each_tool(
    #[case] granted: &[&str],
    #[case] refused: bool,
) {
    let steps = vec![
        ("focus_main", Command::FocusMain),
        ("select_layout", Command::SelectLayout(LayoutId::Wide)),
    ];
    let response = run_request(Request::MutateBatch(steps), Some("apply_batch"), &|name| {
        granted.contains(&name)
    });
    assert_eq!(denied(&response), refused, "{response:?}");
}

/// An agent's change leaves one arrangement the agents page can put back, and the page's
/// model counts it until the undo spends it.
#[test]
fn an_agent_change_is_counted_for_the_agents_page_until_undone() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let (reply, _receiver) = oneshot::channel();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            request: Request::Mutate(Command::CycleLayout { forward: true }),
            grant: Some("cycle_layout"),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    assert!(ops.last_arrangement_snapshot().is_some());
    assert_eq!(preferences_model(&fx.session).general.mcp_undo_count, 1);
    ops.undo_last_arrangement(&mut fx.session);
    assert_eq!(preferences_model(&fx.session).general.mcp_undo_count, 0);
}
