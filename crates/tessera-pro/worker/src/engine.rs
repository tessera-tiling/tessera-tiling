// SPDX-License-Identifier: Elastic-2.0
//! QuickJS session used by the `tessera-layout-worker` sidecar.
//!
//! The session keeps one QuickJS runtime and one classic-script context alive
//! so module-level JavaScript state persists between evaluations, exactly like
//! a per-layout JavaScriptCore instance. The runtime has a hard
//! wall-clock interrupt, a heap limit, and a stack limit. No module loader,
//! filesystem, process, or network API is registered.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde_json::Value;
use tessera_core::geometry::Rect;
use tessera_core::model::IdentityField;
use tessera_protocol::request::{
    JsWindow, LayoutChange, LayoutOperation, LayoutRequest, WindowRole,
};
use tessera_protocol::response::{JsFrame, LayoutErrorCode, LayoutResponse};

use crate::geometry::screen_rect;

/// Maximum QuickJS heap in bytes (32 MiB).
pub const JS_HEAP_LIMIT: usize = 32 * 1024 * 1024;

/// Maximum QuickJS stack in bytes (1 MiB).
pub const JS_STACK_LIMIT: usize = 1024 * 1024;

mod sandbox;
mod validate;

use sandbox::Session;
use validate::{parse_assignments, parse_updated_state, validate_request};

#[derive(Debug)]
struct Failure {
    code: LayoutErrorCode,
    message: String,
    /// The QuickJS heap ran out: the context that raised it is never reused.
    exhausted_heap: bool,
}

/// A window as the script sees it: the wire window plus the `appId` and `role`
/// shorthands the layout API documents, derived here so the protocol keeps one
/// field per fact.
#[derive(serde::Serialize)]
struct ScriptWindow<'a> {
    #[serde(flatten)]
    window: &'a JsWindow,
    #[serde(rename = "appId", skip_serializing_if = "Option::is_none")]
    app_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<&'static str>,
}

impl<'a> From<&'a JsWindow> for ScriptWindow<'a> {
    fn from(window: &'a JsWindow) -> Self {
        let app_id = window.application_identity.as_ref().and_then(|identity| {
            IdentityField::ALL.iter().find_map(|&field| {
                match field {
                    IdentityField::WmClass => &identity.wm_class,
                    IdentityField::BundleId => &identity.bundle_id,
                    IdentityField::ProcessName => &identity.process_name,
                    IdentityField::AppUserModelId => &identity.app_user_model_id,
                    IdentityField::AppId => &identity.app_id,
                    IdentityField::Any => return None,
                }
                .as_deref()
            })
        });
        let role = window.window_role.map(|role| match role {
            WindowRole::Normal => "normal",
            WindowRole::Dialog => "dialog",
            WindowRole::Modal => "modal",
            WindowRole::Desktop => "desktop",
            WindowRole::Dock => "dock",
            WindowRole::Splash => "splash",
        });
        Self {
            window,
            app_id,
            role,
        }
    }
}

impl Failure {
    fn new(code: LayoutErrorCode, message: impl Into<String>) -> Self {
        // Same cut as the app applies when rendering (`custom_layout_error_message`),
        // so the frame never carries text that would be dropped anyway.
        let message = crate::sanitize_diagnostic(&message.into());
        Self {
            code,
            message,
            exhausted_heap: false,
        }
    }

    fn deadline() -> Self {
        Self::new(
            LayoutErrorCode::DeadlineExceeded,
            "JavaScript exceeded its deadline",
        )
    }

    fn into_response(self) -> LayoutResponse {
        LayoutResponse::failure(tessera_protocol::PROTOCOL_VERSION, self.code, self.message)
    }
}

/// Owns the persistent QuickJS session and applies the protocol contract.
#[derive(Default)]
pub struct LayoutEngine {
    source: Option<String>,
    session: Option<Session>,
}

impl LayoutEngine {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates one request, always returning a response with an explicit
    /// error slot instead of panicking.
    pub fn evaluate(&mut self, request: &LayoutRequest) -> LayoutResponse {
        let started = Instant::now();
        if let Err(failure) = validate_request(request) {
            return failure.into_response();
        }

        let Some(expires_at) = started.checked_add(Duration::from_millis(request.timeout_ms))
        else {
            return Failure::new(
                LayoutErrorCode::InvalidRequest,
                "timeout_ms exceeds the clock range",
            )
            .into_response();
        };
        if let Err(failure) = self.ensure_session(request, expires_at) {
            return failure.into_response();
        }

        match self.run_before_deadline(request, expires_at) {
            Ok(response) => response,
            Err(failure) => {
                if failure.code == LayoutErrorCode::DeadlineExceeded || failure.exhausted_heap {
                    // Never reuse a context that was interrupted mid-execution,
                    // nor one whose module globals filled the heap: every later
                    // evaluation in it would fail the same way.
                    self.session = None;
                    self.source = None;
                }
                failure.into_response()
            }
        }
    }

    /// Reloads the session when the script source changed.
    fn ensure_session(
        &mut self,
        request: &LayoutRequest,
        expires_at: Instant,
    ) -> Result<(), Failure> {
        if self.source.as_deref() != Some(request.source.as_str()) {
            self.session = None;
            self.source = None;
            let session = Session::load(&request.source, expires_at)?;
            self.source = Some(request.source.clone());
            self.session = Some(session);
        }
        Ok(())
    }

    fn run_before_deadline(
        &self,
        request: &LayoutRequest,
        expires_at: Instant,
    ) -> Result<LayoutResponse, Failure> {
        let Some(session) = self.session.as_ref() else {
            return Err(Failure::new(
                LayoutErrorCode::Internal,
                "layout session disappeared after loading",
            ));
        };
        session.begin(expires_at);
        let result = self.run(session, request);
        // Also account for Rust validation/serialization and short JS calls
        // that finish between QuickJS interrupt polls.
        if Instant::now() >= expires_at {
            Err(Failure::deadline())
        } else {
            result
        }
    }

    fn run(&self, session: &Session, request: &LayoutRequest) -> Result<LayoutResponse, Failure> {
        let screen = screen_rect(&request.screen_frame)
            .map_err(|detail| Failure::new(LayoutErrorCode::InvalidRequest, detail.to_string()))?;
        let effective_state = request
            .state
            .clone()
            .or_else(|| session.initial_state.clone());
        let commands = session.commands.clone();
        let state_json =
            if request.state.is_none() && matches!(request.operation, LayoutOperation::Evaluate) {
                // Preserve the script's initialState (including undefined) for
                // geometry calls when the host has not supplied a snapshot.
                String::new()
            } else {
                effective_state
                    .as_ref()
                    .map(serialize)
                    .transpose()?
                    .unwrap_or_else(|| "null".to_owned())
            };

        let (assignments, state) =
            dispatch_operation(session, request, screen, effective_state, state_json)?;

        Ok(LayoutResponse {
            protocol_version: tessera_protocol::PROTOCOL_VERSION,
            assignments,
            state,
            commands,
            extends: session.extends.clone(),
            error: None,
        })
    }
}

type Outcome = (Option<BTreeMap<String, JsFrame>>, Option<Value>);

fn dispatch_operation(
    session: &Session,
    request: &LayoutRequest,
    screen: Rect,
    effective_state: Option<Value>,
    state_json: String,
) -> Result<Outcome, Failure> {
    match &request.operation {
        LayoutOperation::Describe => run_describe(effective_state),
        LayoutOperation::Evaluate if request.windows.is_empty() => {
            Ok((Some(BTreeMap::new()), effective_state))
        }
        LayoutOperation::Evaluate => {
            let raw = evaluate_frames(session, request, state_json)?;
            Ok((parse_assignments(&raw, request, screen)?, effective_state))
        }
        LayoutOperation::Change { change } => {
            run_change(session, change, state_json, effective_state)
        }
        LayoutOperation::Command {
            command,
            focused_window,
        } => run_command(
            session,
            command,
            focused_window,
            state_json,
            effective_state,
        ),
    }
}

fn run_describe(effective_state: Option<Value>) -> Result<Outcome, Failure> {
    Ok((None, effective_state))
}

fn run_change(
    session: &Session,
    change: &LayoutChange,
    state_json: String,
    effective_state: Option<Value>,
) -> Result<Outcome, Failure> {
    let change_json = serialize(&change.to_js_object())?;
    let raw = session.call("__tessera_update", (change_json, state_json))?;
    Ok((None, parse_updated_state(&raw)?.or(effective_state)))
}

fn run_command(
    session: &Session,
    command: &str,
    focused_window: &Option<String>,
    state_json: String,
    effective_state: Option<Value>,
) -> Result<Outcome, Failure> {
    let focused_json = match focused_window {
        Some(id) => serialize(id)?,
        None => String::new(),
    };
    let raw = session.call(
        "__tessera_command",
        (command.to_owned(), state_json, focused_json),
    )?;
    Ok((None, parse_updated_state(&raw)?.or(effective_state)))
}

fn evaluate_frames(
    session: &Session,
    request: &LayoutRequest,
    state_json: String,
) -> Result<String, Failure> {
    if session.extends.is_some() && request.extended_frames.is_none() {
        return Err(Failure::new(
            LayoutErrorCode::UnsupportedOperation,
            "declared extension requires host-resolved extended_frames; inspect with describe first",
        ));
    }
    let (windows_json, screen_json, extended_json) = frame_inputs(request)?;
    session.call(
        "__tessera_frames",
        (windows_json, screen_json, state_json, extended_json),
    )
}

fn frame_inputs(request: &LayoutRequest) -> Result<(String, String, String), Failure> {
    let scripted: Vec<ScriptWindow> = request.windows.iter().map(ScriptWindow::from).collect();
    Ok((
        serialize(&scripted)?,
        serialize(&request.screen_frame)?,
        match &request.extended_frames {
            Some(frames) => serialize(frames)?,
            None => String::new(),
        },
    ))
}

fn serialize<T: serde::Serialize>(value: &T) -> Result<String, Failure> {
    serde_json::to_string(value).map_err(|error| {
        Failure::new(
            LayoutErrorCode::Internal,
            format!("could not encode request for JavaScript: {error}"),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_new_sanitizes_control_chars_and_truncates() {
        let short = Failure::new(LayoutErrorCode::JsException, "plain error");
        assert_eq!(short.message, "plain error");

        let ctrl = Failure::new(
            LayoutErrorCode::JsException,
            "\u{0007}\u{001b}[2JFAKE\nerror",
        );
        assert_eq!(ctrl.message, "[2JFAKEerror");
        assert!(!ctrl.message.contains('\u{0007}'));
        assert!(!ctrl.message.contains('\u{001b}'));
        assert!(!ctrl.message.contains('\n'));

        let huge = "x".repeat(3 * 1024 * 1024);
        let truncated = Failure::new(LayoutErrorCode::JsException, huge);
        assert_eq!(truncated.message.chars().count(), 241);
        assert!(truncated.message.ends_with('…'));
    }
}
