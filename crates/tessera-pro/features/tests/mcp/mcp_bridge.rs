// SPDX-License-Identifier: Elastic-2.0
//! The daemon side of the MCP control port: jobs run on the session, and a
//! mutation is `confirmed` only from an observed backend snapshot (or from
//! policy state with no standing divergence), never from the request itself.
use common::*;
use tessera_app_test_support::harness as common;

use std::time::{Duration, Instant};

use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_backend::{BackendEvent, WindowId};
use tessera_control::{CONFIRM_DEADLINE, Request, Response};
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_core::mcp::{Basis, Outcome, RejectCode, ToolClass, UnconfirmedReason};
use tessera_core::model::{ArrangementMode, OutputId, WorkspaceId};
use tessera_mcp::policy::Policy;
use tessera_mcp::tools::{ToolSpec, registry};
use tokio::sync::oneshot::{self, Receiver};

const W1: WindowId = WindowId::new(1);

/// Output 1 is the second output by position: `SCREEN_B` in the fake inventory.
const OUTPUT_B: OutputId = OutputId::new(1);

fn w1_on_workspace_two() -> tessera_backend::Snapshot {
    let mut inventory = snapshot();
    inventory.windows[0].membership = tessera_core::WorkspaceId::new(2).into();
    inventory
}

/// A tool the control policy admits, as `call_as` carries it for a mutation.
fn mutating_tool() -> &'static ToolSpec {
    registry()
        .iter()
        .find(|spec| spec.class == ToolClass::Mutate)
        .expect("the registry has a mutating tool")
}

fn submit_as(
    fx: &mut Fixture,
    ops: &mut PendingOps,
    request: Request,
    tool: Option<&'static ToolSpec>,
    now: Instant,
) -> Receiver<Response> {
    let (reply, receiver) = oneshot::channel();
    ops.submit(
        &mut fx.session,
        &|name| tool.is_some() && Policy::control().permits_name(name),
        ControlJob {
            number: None,
            request,
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        now,
    );
    receiver
}

/// A read: it needs no tool.
fn submit(
    fx: &mut Fixture,
    ops: &mut PendingOps,
    request: Request,
    now: Instant,
) -> Receiver<Response> {
    submit_as(fx, ops, request, None, now)
}

fn mutate(
    fx: &mut Fixture,
    ops: &mut PendingOps,
    command: Command,
    now: Instant,
) -> Receiver<Response> {
    submit_as(
        fx,
        ops,
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: mutating_tool().name,
            command,
        }),
        Some(mutating_tool()),
        now,
    )
}

fn outcome(response: Response) -> Outcome {
    match response {
        Response::Mutation(outcome, _) => outcome,
        other => panic!("expected a mutation answer, got {other:?}"),
    }
}

/// One tick of the controller: the session observes, then pending ops evaluate.
fn tick(fx: &mut Fixture, ops: &mut PendingOps, now: Instant) {
    fx.tick();
    ops.evaluate(&fx.session, now);
}

mod confirm;
mod effects;
mod jobs;
mod preflight;
mod reads;
