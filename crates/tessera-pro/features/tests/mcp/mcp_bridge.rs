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

fn action_sample(name: &str, enabled: bool) -> (serde_json::Value, Option<&'static str>) {
    use serde_json::json;
    let none = json!({});
    match name {
        "select_layout" => (json!({"layout":"wide"}), Some("select-wide-layout")),
        "select_custom_layout" => (json!({"key":"spiral"}), None),
        "cycle_layout" => (none, Some("cycle-layout")),
        "set_main_ratio" => (json!({"ratio":0.65}), None),
        "adjust_main_pane" => (json!({"direction":"expand"}), Some("expand-main")),
        "focus_direction" => (json!({"direction":"clockwise"}), Some("focus-cw")),
        "swap_direction" => (json!({"direction":"clockwise"}), Some("swap-cw")),
        "focus_main" => (none, Some("focus-main")),
        "swap_main" => (none, Some("swap-main")),
        "swap_windows" => (json!({"left":1,"right":2}), None),
        "move_window_to_output" => (json!({"window":1,"output":1}), None),
        "throw_focused_to_workspace" => (json!({"workspace":"right"}), Some("throw-space-right")),
        "set_tiling" => (json!({"enabled":!enabled}), Some("toggle-tiling")),
        "focus_window" => (json!({"window":2}), None),
        "set_window_floating" => (json!({"window":1,"floating":true}), Some("toggle-float")),
        "set_window_sticky" => (json!({"window":1,"sticky":true}), Some("toggle-sticky")),
        "move_window_to_workspace" => (json!({"window":1,"workspace":1}), None),
        "assign_scratchpad" => (none, Some("assign-scratchpad")),
        "toggle_scratchpad" => (none, Some("toggle-scratchpad")),
        "toggle_zoom_focused" => (none, Some("toggle-zoom-focused")),
        "focus_previous_window" => (none, Some("focus-previous-window")),
        "select_previous_workspace" => (none, Some("select-previous-workspace")),
        "toggle_presentation_mode" => (none, Some("toggle-presentation-mode")),
        "save_preset" | "apply_preset" => (json!({"name":"work"}), None),
        "equalize_splits" => (none, Some("equalize-splits")),
        "flip_bsp_split" => (none, Some("flip-bsp-split")),
        "set_main_pane_count" => (json!({"count":2}), Some("increase-main")),
        "focus_same_app" => (none, Some("focus-next-same-app")),
        "save_focused_window_rule" => (none, Some("save-focused-window-rule")),
        "apply_batch" => (
            json!({"commands":[{"tool":"set_tiling","arguments":{"enabled":!enabled}}]}),
            Some("toggle-tiling"),
        ),
        "list_presets"
        | "restore_last_arrangement"
        | "get_tiling_state"
        | "list_windows"
        | "list_workspaces"
        | "list_outputs"
        | "get_active_window"
        | "get_capabilities"
        | "get_reconciliation" => (none, None),
        _ => panic!("undriven tool {name}"),
    }
}

#[rstest::rstest]
fn every_action_through_the_tool(
    #[values(
        tessera_ui::Platform::Linux,
        tessera_ui::Platform::MacOs,
        tessera_ui::Platform::Windows
    )]
    platform: tessera_ui::Platform,
    #[values(true, false)] enabled: bool,
) {
    use tessera_app_test_support::control_walk::actions;
    let mut faults = actions::Faults::default();
    for spec in registry() {
        let name = spec.name;
        let (args, key) = action_sample(name, enabled);
        let request = spec
            .build(&args)
            .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let mut fx = actions::on(platform, key.unwrap_or_default(), enabled);
        let mut ops = PendingOps::default();
        let start = Instant::now();
        let mut answer = submit_as(&mut fx, &mut ops, request, Some(spec), start);
        // A tick of the fixture drains the focus requests before the desktop can report them.
        actions::settle_action(&mut fx);
        ops.evaluate(&fx.session, start + Duration::from_millis(3));
        ops.evaluate(
            &fx.session,
            start + CONFIRM_DEADLINE + Duration::from_secs(1),
        );
        let reply = answer.try_recv().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!matches!(reply, Response::Unavailable), "{name}");
        if let Some(id) = key {
            let mut reference = actions::on(platform, id, enabled);
            actions::press(&mut reference, id);
            if actions::effect(&fx) != actions::effect(&reference) {
                faults.record("tool", name);
            }
        }
    }
    faults.check(&["tool"], platform, enabled);
}
