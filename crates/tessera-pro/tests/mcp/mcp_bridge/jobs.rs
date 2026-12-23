// SPDX-License-Identifier: Elastic-2.0
use super::*;
use tessera_app_test_support::FakeCustomLayouts;

#[tokio::test(flavor = "current_thread")]
async fn bridge_call_queues_a_job_and_returns_the_tick_answer() {
    use tessera_app::platform::wake_channel;
    use tessera_mcp::port::ControlPort;
    use tessera_pro::mcp::McpBridge;

    let (waker, _wakes) = wake_channel().unwrap();
    let (queue, jobs) = std::sync::mpsc::sync_channel(1);
    let bridge = McpBridge::new(queue, waker);

    let call = bridge.call(
        None,
        Request::Read(tessera_control::ReadRequest::ReadState),
        CONFIRM_DEADLINE,
    );
    let job = jobs
        .try_recv()
        .expect("the call queued its job synchronously");
    job.reply.send(Response::Unavailable).unwrap();
    assert_eq!(call.await, Response::Unavailable);
}

#[tokio::test(flavor = "current_thread")]
async fn bridge_call_carries_the_admitted_tool_into_the_job() {
    use tessera_app::platform::wake_channel;
    use tessera_mcp::port::ControlPort;
    use tessera_pro::mcp::McpBridge;

    let (waker, _wakes) = wake_channel().unwrap();
    let (queue, jobs) = std::sync::mpsc::sync_channel(1);
    let bridge = McpBridge::new(queue, waker);

    let _call = bridge.call(
        Some(mutating_tool()),
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: mutating_tool().name,
            command: Command::FocusMain,
        }),
        CONFIRM_DEADLINE,
    );
    let job = jobs.try_recv().expect("the call queued its job");
    assert!(
        matches!(job.request,Request::Agent(tessera_control::AgentRequest::Mutate{tool,..}) if tool==mutating_tool().name)
    );
}

#[tokio::test(flavor = "current_thread")]
async fn bridge_call_without_an_answer_is_unavailable_not_invented() {
    use tessera_app::platform::wake_channel;
    use tessera_mcp::port::ControlPort;
    use tessera_pro::mcp::McpBridge;

    let (waker, _wakes) = wake_channel().unwrap();
    let (queue, jobs) = std::sync::mpsc::sync_channel(1);
    let bridge = McpBridge::new(queue, waker);
    let call = bridge.call(
        None,
        Request::Read(tessera_control::ReadRequest::ReadState),
        Duration::from_millis(5),
    );
    drop(jobs.try_recv().unwrap()); // the daemon dropped the reply sender
    assert_eq!(call.await, Response::Unavailable);
}

#[tokio::test(flavor = "current_thread")]
async fn a_full_queue_answers_busy_at_once_without_dropping_the_jobs_it_holds() {
    use tessera_app::platform::wake_channel;
    use tessera_mcp::port::ControlPort;
    use tessera_pro::mcp::McpBridge;

    let (waker, _wakes) = wake_channel().unwrap();
    let (queue, jobs) = std::sync::mpsc::sync_channel(1);
    let bridge = McpBridge::new(queue, waker);

    let _queued = bridge.call(
        None,
        Request::Read(tessera_control::ReadRequest::ReadState),
        CONFIRM_DEADLINE,
    );
    let refused = bridge.call(
        None,
        Request::Read(tessera_control::ReadRequest::ReadWindows),
        CONFIRM_DEADLINE,
    );
    // A blocked queue would answer only at the deadline; a silent drop would
    // never answer at all.
    assert_eq!(
        refused.await,
        Response::Busy,
        "the full queue must refuse, not block and not vanish"
    );
    let held = jobs.try_recv().expect("the first call stays queued");
    assert_eq!(
        held.request,
        Request::Read(tessera_control::ReadRequest::ReadState),
        "nothing was dropped"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_closed_queue_is_unavailable_not_busy() {
    use tessera_app::platform::wake_channel;
    use tessera_mcp::port::ControlPort;
    use tessera_pro::mcp::McpBridge;

    let (waker, _wakes) = wake_channel().unwrap();
    let (queue, jobs) = std::sync::mpsc::sync_channel(1);
    drop(jobs); // the daemon shut down
    let bridge = McpBridge::new(queue, waker);
    assert_eq!(
        bridge
            .call(
                None,
                Request::Read(tessera_control::ReadRequest::ReadState),
                Duration::from_millis(5)
            )
            .await,
        Response::Unavailable
    );
}

const FOLLOW: &str = "layouts: [tall]\nfollow-space-thrown-windows: true\n";
const RETURN: &str = "layouts: [tall]\nfollow-space-thrown-windows: false\n";

fn throw_w1_to_workspace_two(
    fx: &mut Fixture,
    ops: &mut PendingOps,
    t0: Instant,
) -> Receiver<Response> {
    let command = Command::MoveWindowToWorkspace {
        window: W1,
        workspace: WorkspaceId::new(2),
    };
    mutate(fx, ops, command, t0)
}

/// A throw that follows the window ends with the user on the destination: the
/// window being there is not enough, the backend must show that space active.
#[test]
fn a_following_throw_waits_for_the_backend_to_activate_the_workspace() {
    let mut fx = fixture_with(FOLLOW, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let mut reply = throw_w1_to_workspace_two(&mut fx, &mut ops, t0);

    *fx.shared.inventory.lock().unwrap() = Some(w1_on_workspace_two());
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "the window is there but the backend still shows workspace 0 active"
    );

    let mut inventory = w1_on_workspace_two();
    inventory.workspace = tessera_core::WorkspaceId::new(2);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(200));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

/// A throw that returns the user one second later visits the destination only
/// briefly, so the active space is no steady state to wait for.
#[test]
fn a_returning_throw_is_confirmed_by_the_window_alone() {
    let mut fx = fixture_with(RETURN, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let mut reply = throw_w1_to_workspace_two(&mut fx, &mut ops, t0);

    *fx.shared.inventory.lock().unwrap() = Some(w1_on_workspace_two());
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

/// Raising the window limit minimizes a window and reflows the rest: the
/// reflow is policy, the minimize is the backend's to show.
#[test]
fn a_window_limit_minimize_waits_for_the_backend_to_show_the_window_iconic() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    for _ in 0..3 {
        fx.tick();
    }
    fx.shared.take();
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let mut reply = mutate(&mut fx, &mut ops, Command::IncreaseWindowMaxCount, t0);
    let minimized: u64 = fx
        .shared
        .take()
        .iter()
        .find_map(|line| line.strip_prefix("minimize:")?.parse().ok())
        .expect("a limit of one minimizes a window on the output holding two");

    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "the backend has not shown window {minimized} iconic"
    );

    let mut inventory = snapshot();
    inventory.windows[(minimized - 1) as usize].state.iconic =
        tessera_core::observed::Observed::Known(true);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(200));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

#[test]
fn select_custom_layout_waits_for_the_script_and_refuses_unknown_keys() {
    let mut fx = fixture_in(tempfile::tempdir().unwrap(), CONFIG, Some(snapshot()));
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral",
            "function layout() {}",
        )])));
    let mut ops = PendingOps::default();
    let tool = tessera_mcp::tools::tool("select_custom_layout");

    let mut missing = submit_as(
        &mut fx,
        &mut ops,
        Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(
            "missing".into(),
        )),
        tool,
        Instant::now(),
    );
    assert_eq!(
        outcome(missing.try_recv().expect("answered at once")),
        Outcome::Rejected {
            code: RejectCode::InvalidArgument,
            detail: None
        }
    );

    let mut denied = submit_as(
        &mut fx,
        &mut ops,
        Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(
            "spiral".into(),
        )),
        None,
        Instant::now(),
    );
    assert_eq!(
        outcome(denied.try_recv().expect("answered at once")),
        Outcome::Rejected {
            code: RejectCode::PolicyDenied,
            detail: None
        }
    );
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );

    let t0 = Instant::now();
    let mut reply = submit_as(
        &mut fx,
        &mut ops,
        Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(
            "spiral".into(),
        )),
        tool,
        t0,
    );
    // The double never finishes an evaluation: an observation alone confirms nothing.
    tick(&mut fx, &mut ops, t0);
    assert!(matches!(
        reply.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    tick(&mut fx, &mut ops, t0 + CONFIRM_DEADLINE);
    assert_eq!(
        outcome(reply.try_recv().expect("answered at the deadline")),
        Outcome::Unconfirmed {
            reason: UnconfirmedReason::Timeout,
            windows: vec![],
            detail: None,
        }
    );
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|l| l.key.as_str()),
        Some("spiral")
    );
    // The state the agent reads names the custom layout, not the native one under it.
    match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadState),
        Instant::now(),
    )
    .try_recv()
    .unwrap()
    {
        Response::State(state) => assert_eq!(state.layout, "spiral"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn select_custom_layout_is_refused_without_pro() {
    let mut fx = fixture_in(tempfile::tempdir().unwrap(), CONFIG, Some(snapshot()));
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral",
            "function layout() {}",
        )])));
    fx.session.with_feature_access(free());
    let mut ops = PendingOps::default();

    let mut reply = submit_as(
        &mut fx,
        &mut ops,
        Request::Agent(tessera_control::AgentRequest::SelectCustomLayout(
            "spiral".into(),
        )),
        tessera_mcp::tools::tool("select_custom_layout"),
        Instant::now(),
    );
    assert_eq!(
        outcome(reply.try_recv().expect("answered at once")),
        Outcome::Rejected {
            code: RejectCode::Layout,
            detail: None
        }
    );
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}

#[path = "../../../tessera-mcp/tests/common/sample_arguments.rs"]
mod sample_arguments;

/// A backend that shows nothing after a request confirms nothing, whichever tool asked.
#[test]
fn no_changing_tool_is_confirmed_without_an_observation() {
    let mut waited = 0;
    for spec in registry()
        .iter()
        .filter(|spec| spec.class == ToolClass::Mutate)
    {
        let mut fx = fixture_with(CONFIG, Some(snapshot()));
        fx.session
            .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
                "spiral",
                "function layout() {}",
            )])));
        let mut ops = PendingOps::default();
        let t0 = Instant::now();
        let request = spec
            .build(&sample_arguments::sample_arguments(spec.name))
            .unwrap();
        let mut reply = submit_as(&mut fx, &mut ops, request, Some(spec), t0);
        ops.evaluate(&fx.session, t0 + Duration::from_millis(100));
        ops.evaluate(&fx.session, t0 + CONFIRM_DEADLINE);
        match outcome(reply.try_recv().expect("answered at the deadline")) {
            Outcome::Confirmed { .. } => panic!("{} was confirmed", spec.name),
            Outcome::Unconfirmed { reason, .. } => {
                assert_eq!(reason, UnconfirmedReason::Timeout, "{}", spec.name);
                waited += 1;
            }
            Outcome::NoChange | Outcome::Rejected { .. } | Outcome::Unsupported { .. } => {}
        }
    }
    assert!(waited > 5, "only {waited} tools reached the backend");
}
