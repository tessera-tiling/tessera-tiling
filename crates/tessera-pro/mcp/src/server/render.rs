// SPDX-License-Identifier: Elastic-2.0
//! The tool and resource calls a client makes, run and audited: turning port
//! responses into MCP results and errors, and the audit line of each call.

use std::time::Instant;

use rmcp::ErrorData as McpError;
use rmcp::RoleServer;
use rmcp::handler::server::common::schema_for_output;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorCode, ReadResourceRequestParams,
    ReadResourceResponse, ReadResourceResult, ResourceContents, SubscribeRequestParams,
    UnsubscribeRequestParams,
};
use rmcp::schemars::{self, JsonSchema};
use rmcp::service::Peer;
use serde::Serialize;
use serde_json::{Value, json};

use tessera_core::mcp::{Outcome, RejectCode, ToolClass};

use super::TesseraServer;
use crate::resources;
use crate::skills::Catalog;
use crate::tools::tool;
use tessera_control::{CONFIRM_DEADLINE, Request, Response, StateView, reject_text};

/// A refused or over-busy read, in the same JSON-RPC error for every reason:
/// the tool vocabulary in `data`, so one client handles both paths.
const REJECTED: ErrorCode = ErrorCode(-32000);

/// Log target of every audit line; the connection listener emits on the same one.
pub const AUDIT_TARGET: &str = "tessera::mcp::audit";

pub(super) const JSON_MIME: &str = "application/json";

/// `confirmed`/`no_change`/... for mutations, `ok` for reads, `rejected` for errors.
fn outcome_label(result: &CallToolResult) -> &str {
    result
        .structured_content
        .as_ref()
        .and_then(|body| body.get("outcome"))
        .and_then(Value::as_str)
        .unwrap_or(if result.is_error == Some(true) {
            "rejected"
        } else {
            "ok"
        })
}

fn rejected(code: RejectCode, detail: Option<String>) -> CallToolResult {
    CallToolResult::structured_error(to_json(&Outcome::Rejected { code, detail }))
}

fn to_json(value: &impl Serialize) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// `structuredContent` must be an object, so lists and scalars get a key.
fn object(key: &str, value: Value) -> Value {
    match value {
        Value::Object(_) => value,
        other => json!({ key: other }),
    }
}

/// The closed `outputSchema` of a tool: the wire shape of what `render` puts in
/// `structuredContent`. These mirror the port views (`StateView`, ...); the
/// `tools_schema` tests hold each to the serialized key set of the real type.
pub(crate) fn output<T: JsonSchema + 'static>() -> Value {
    Value::Object(schema_for_output::<T>().as_ref().clone())
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct StateOut {
    workspace: u32,
    scope: String,
    layout: String,
    main_ratio: f64,
    tiling_enabled: bool,
    window_count: usize,
    zoomed_window: Option<u64>,
    scratchpad_window: Option<u64>,
    scratchpad_visible: bool,
    presentation_mode: bool,
    smart_gaps: String,
    /// The layout of every tiled monitor. `layout` and `main_ratio` name only the monitor a
    /// layout tool changes.
    outputs: Vec<OutputLayoutOut>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct OutputLayoutOut {
    id: u32,
    layout: String,
    main_ratio: f64,
    main_pane_count: usize,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct PresetOut {
    name: String,
    layout: String,
    main_pane_ratio: f64,
    main_pane_count: usize,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct PresetsOut {
    presets: Vec<PresetOut>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct FrameOut {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct WindowOut {
    id: u64,
    class: Option<String>,
    instance: Option<String>,
    output: u32,
    workspace: u32,
    floating: bool,
    sticky: bool,
    minimized: bool,
    off_space: bool,
    fullscreen: bool,
    frame: Option<FrameOut>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct WindowsOut {
    windows: Vec<WindowOut>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct ActiveWindowOut {
    window: Option<WindowOut>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct WorkspacesOut {
    active: u32,
    count: usize,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct OutputOut {
    id: u32,
    name: String,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct OutputsOut {
    value: Vec<OutputOut>,
}

/// The two fixed keys, then one boolean per backend operation (wire-named by the backend).
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars")]
pub(crate) struct CapabilitiesOut {
    missing_tiling_operations: Vec<String>,
    custom_layouts: Vec<String>,
    #[serde(flatten)]
    operations: std::collections::BTreeMap<String, bool>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct ReconciliationOut {
    divergences: Vec<DivergenceOut>,
    explained: Vec<ExplainedOut>,
    /// Windows whose request is out and whose answer is not due yet.
    pending: Vec<u64>,
    orders: Vec<OrderOut>,
    resync_required: bool,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct RectOut {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct DivergenceOut {
    window: u64,
    /// `frame_mismatch`, `still_mapped`, `wrong_workspace` or `missing`.
    kind: String,
    attempts: u8,
    exhausted: bool,
    requested: Option<RectOut>,
    observed: Option<RectOut>,
    expected_workspace: Option<u32>,
    observed_workspace: Option<u32>,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct ExplainedOut {
    window: u64,
    /// `applied`, `clamped`, `rejected` or `suppressed`.
    status: String,
    requested: RectOut,
    effective: RectOut,
}

#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
pub(crate) struct OrderOut {
    window: u64,
    /// `frame`, `iconify` or `workspace`.
    order: String,
    frame: Option<RectOut>,
    workspace: Option<u32>,
    generation: u64,
    attempts: u8,
    /// `unsent`, `running`, `paused` or `over`.
    wait: String,
    /// Milliseconds until the answer is due (`running`) or left on resume (`paused`).
    due_in_ms: Option<u64>,
    /// Status of the window manager's latest answer, if any.
    outcome: Option<String>,
    given_up: bool,
    slow: bool,
}

// The four types below are schema-only: the runtime renders the core's
// `Outcome`, so they exist only to build the tool `outputSchema`.
#[allow(dead_code)]
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars")]
#[serde(rename_all = "snake_case")]
pub(crate) enum BasisOut {
    Backend,
}

#[allow(dead_code)]
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars")]
#[serde(rename_all = "snake_case")]
pub(crate) enum UnconfirmedReasonOut {
    Timeout,
    Divergence,
    ConnectionClosed,
}

/// Mirrors `RejectCode` (core): the `tools_schema` test keeps the two in step.
#[allow(dead_code)]
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars")]
#[serde(rename_all = "snake_case")]
pub(crate) enum RejectCodeOut {
    PolicyDenied,
    RateLimited,
    ResyncRequired,
    InvalidArgument,
    UnknownWindow,
    UnknownOutput,
    NoActiveWindow,
    NoTiledWindows,
    NoWindowInDirection,
    InvalidMainPaneCount,
    EmptyConfiguredLayouts,
    InvalidResizeStep,
    InvalidScreenIndex,
    NoOutputs,
    WorkspaceTopologyUnavailable,
    InvalidWorkspace,
    Layout,
    BackendFailed,
    Unavailable,
    Busy,
}

/// A mutation's answer: the outcome tag, its detail and the state after. A
/// rejection is an error result and may come without a state.
#[allow(dead_code)]
#[derive(Serialize, JsonSchema)]
#[schemars(crate = "schemars", deny_unknown_fields)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub(crate) enum MutationOut {
    Confirmed {
        basis: BasisOut,
        /// `true` when an undo left what was changed after the agent.
        #[serde(skip_serializing_if = "Option::is_none")]
        undone_in_part: Option<bool>,
        state: StateOut,
    },
    NoChange {
        /// `true` when an undo left what was changed after the agent.
        #[serde(skip_serializing_if = "Option::is_none")]
        undone_in_part: Option<bool>,
        state: StateOut,
    },
    Rejected {
        code: RejectCodeOut,
        detail: Option<String>,
        state: Option<StateOut>,
    },
    Unsupported {
        facet: String,
        state: StateOut,
    },
    Unconfirmed {
        reason: UnconfirmedReasonOut,
        /// Ids of the windows that kept another frame, for a `divergence`.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        windows: Vec<u64>,
        /// What the change ran into, such as the error of a custom layout script.
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
        /// `true` when an undo left what was changed after the agent.
        #[serde(skip_serializing_if = "Option::is_none")]
        undone_in_part: Option<bool>,
        state: StateOut,
    },
}

fn mutation(outcome: &Outcome, state: &StateView) -> CallToolResult {
    let mut body = to_json(outcome);
    if let Some(map) = body.as_object_mut() {
        map.insert("state".into(), to_json(state));
    }
    if matches!(outcome, Outcome::Rejected { .. }) {
        CallToolResult::structured_error(body)
    } else {
        CallToolResult::structured(body)
    }
}

fn render(response: Response) -> CallToolResult {
    match response {
        Response::State(state) => CallToolResult::structured(to_json(&state)),
        Response::Windows(windows) => CallToolResult::structured(json!({"windows": windows})),
        Response::ActiveWindow(window) => CallToolResult::structured(json!({"window": window})),
        Response::Rules(rules) => CallToolResult::structured(to_json(&rules)),
        Response::Json(value) => CallToolResult::structured(object("value", value)),
        Response::Mutation(outcome, state) => mutation(&outcome, &state),
        Response::UndoneInPart(outcome, state) => {
            let mut result = mutation(&outcome, &state);
            if let Some(Value::Object(body)) = &mut result.structured_content {
                body.insert("undone_in_part".into(), true.into());
            }
            result
        }
        Response::Refused(outcome) => CallToolResult::structured_error(to_json(&outcome)),
        Response::Unavailable => rejected(RejectCode::Unavailable, None),
        Response::Busy => rejected(RejectCode::Busy, None),
    }
}

impl TesseraServer {
    /// A refused read, in the JSON-RPC error the client sees for a policy
    /// denial, a full rate bucket or a full daemon queue: the code is the tool
    /// vocabulary, the message a single sentence.
    pub(super) fn rejected(code: RejectCode) -> McpError {
        McpError::new(
            REJECTED,
            reject_text(code),
            Some(to_json(&Outcome::Rejected { code, detail: None })),
        )
    }

    /// One line per call: who, which tool, how it ended. Never the arguments,
    /// never a title (CONVENTIONS: logs carry ids, not user text).
    pub(super) fn audit_tool(&self, tool: &str, outcome: &str, started: Instant) {
        tracing::info!(
            target: AUDIT_TARGET,
            tool = %tool,
            outcome = %outcome,
            pid = self.peer_pid.unwrap_or(0),
            duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        );
    }

    pub(super) fn audit_resource(&self, resource: &str, outcome: &str, started: Instant) {
        tracing::info!(
            target: AUDIT_TARGET,
            resource = %resource,
            outcome = %outcome,
            pid = self.peer_pid.unwrap_or(0),
            duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        );
    }

    /// `tools/call`: rate limit, policy, the port, and one audit line however
    /// it ends.
    pub(super) async fn call_tool_audited(
        &self,
        request: CallToolRequestParams,
    ) -> Result<CallToolResponse, McpError> {
        let started = Instant::now();
        let found = tool(&request.name);
        let class = found.map_or(ToolClass::Read, |spec| spec.class);
        if !self.admitted(class) {
            let target = found.map_or("<unknown>", |spec| spec.name);
            if let Some(spec) = found {
                self.connection
                    .record(self.connection.number(), spec.name, "rate_limited");
            }
            self.audit_tool(target, "rate_limited", started);
            return Ok(rejected(RejectCode::RateLimited, None).into());
        }
        let Some(spec) = found else {
            // The unknown name is caller-controlled text: it stays out of the log.
            self.audit_tool("<unknown>", "unknown_tool", started);
            return Err(McpError::invalid_params(
                format!("unknown tool `{}`", request.name),
                None,
            ));
        };
        let policy = self.policy.get();
        let number = self.connection.number();
        let result = if policy.permits(spec) {
            let arguments = Value::Object(request.arguments.unwrap_or_default());
            match spec.build(&arguments) {
                Ok(Request::Agent(tessera_control::AgentRequest::MutateBatch(steps)))
                    if steps.iter().any(|(tool, _)| !policy.permits_name(tool)) =>
                {
                    rejected(RejectCode::PolicyDenied, None)
                }
                Ok(request) => render(
                    self.port
                        .call_numbered(spec, request, CONFIRM_DEADLINE, number)
                        .await,
                ),
                Err(error) => rejected(RejectCode::InvalidArgument, Some(error.0)),
            }
        } else {
            rejected(RejectCode::PolicyDenied, None)
        };
        self.connection
            .record(number, spec.name, outcome_label(&result));
        self.audit_tool(spec.name, outcome_label(&result), started);
        Ok(result.into())
    }

    /// `resources/read`: rate limit, the skills catalog or a policy-checked
    /// port read, and one audit line however it ends.
    pub(super) async fn read_resource_audited(
        &self,
        request: ReadResourceRequestParams,
    ) -> Result<ReadResourceResponse, McpError> {
        let started = Instant::now();
        if !self.admitted(ToolClass::Read) {
            let target = if Catalog::is_skill_uri(&request.uri) {
                "skill"
            } else {
                resources::find(&request.uri)
                    .map(|spec| spec.uri)
                    .unwrap_or("<unknown>")
            };
            if let Some(spec) = resources::find(target) {
                self.connection
                    .record(self.connection.number(), spec.grant, "rate_limited");
            }
            self.audit_resource(target, "rate_limited", started);
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        if Catalog::is_skill_uri(&request.uri) {
            return match self.catalog.read(&request.uri) {
                Ok(contents) => {
                    self.audit_resource("skill", "ok", started);
                    Ok(ReadResourceResult::new(vec![contents]).into())
                }
                Err(error) => {
                    self.audit_resource("<unknown>", "unknown_resource", started);
                    Err(McpError::invalid_params(error.to_string(), None))
                }
            };
        }
        let Some(spec) = resources::find(&request.uri) else {
            self.audit_resource("<unknown>", "unknown_resource", started);
            return Err(McpError::invalid_params(
                format!("unknown resource `{}`", request.uri),
                None,
            ));
        };
        let record = |outcome: &str| {
            self.connection
                .record(self.connection.number(), spec.grant, outcome);
            self.audit_resource(spec.uri, outcome, started);
        };
        if !self.policy.get().permits_resource(spec.uri) {
            record("policy_denied");
            return Err(Self::rejected(RejectCode::PolicyDenied));
        }
        let response = self
            .port
            .call(None, Request::Read((spec.request)()), CONFIRM_DEADLINE)
            .await;
        if !self.policy.get().permits_resource(spec.uri) {
            record("policy_denied");
            return Err(Self::rejected(RejectCode::PolicyDenied));
        }
        if matches!(response, Response::Busy) {
            record("busy");
            return Err(Self::rejected(RejectCode::Busy));
        }
        if let Response::Refused(outcome) = &response {
            record("refused");
            return Err(McpError {
                data: Some(to_json(outcome)),
                ..Self::rejected(RejectCode::Unavailable)
            });
        }
        let Some(text) = resources::body(response) else {
            record("unavailable");
            return Err(Self::rejected(RejectCode::Unavailable));
        };
        record("ok");
        Ok(ReadResourceResult::new(vec![
            ResourceContents::text(text, spec.uri).with_mime_type(JSON_MIME),
        ])
        .into())
    }

    /// `resources/subscribe`: rate limit, URI lookup, policy check, and
    /// background listener registration, with one audit line however it ends.
    pub(super) fn subscribe_resource_audited(
        &self,
        request: SubscribeRequestParams,
        peer: &Peer<RoleServer>,
    ) -> Result<(), McpError> {
        let started = Instant::now();
        if !self.admitted(ToolClass::Read) {
            let target = resources::find(&request.uri)
                .map(|spec| spec.uri)
                .unwrap_or("<unknown>");
            self.audit_resource(target, "rate_limited", started);
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        let Some(spec) = resources::find(&request.uri) else {
            self.audit_resource("<unknown>", "unknown_resource", started);
            return Err(McpError::invalid_params(
                format!("unknown resource `{}`", request.uri),
                None,
            ));
        };
        if !self.policy.get().permits_resource(spec.uri) {
            self.audit_resource(spec.uri, "policy_denied", started);
            return Err(Self::rejected(RejectCode::PolicyDenied));
        }
        self.subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(spec.uri)
            .or_insert_with(|| self.activity.listen());
        self.ensure_subscription_listener(peer);
        self.audit_resource(spec.uri, "subscribed", started);
        Ok(())
    }

    /// `resources/unsubscribe`: rate limit, URI lookup, and removal from the
    /// active subscription set, with one audit line however it ends.
    pub(super) fn unsubscribe_resource_audited(
        &self,
        request: UnsubscribeRequestParams,
    ) -> Result<(), McpError> {
        let started = Instant::now();
        if !self.admitted(ToolClass::Read) {
            let target = resources::find(&request.uri)
                .map(|spec| spec.uri)
                .unwrap_or("<unknown>");
            self.audit_resource(target, "rate_limited", started);
            return Err(Self::rejected(RejectCode::RateLimited));
        }
        let Some(spec) = resources::find(&request.uri) else {
            self.audit_resource("<unknown>", "unknown_resource", started);
            return Err(McpError::invalid_params(
                format!("unknown resource `{}`", request.uri),
                None,
            ));
        };
        self.subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(spec.uri);
        self.audit_resource(spec.uri, "unsubscribed", started);
        Ok(())
    }
}
