// SPDX-License-Identifier: Elastic-2.0
//! The QuickJS sandbox: the prelude, one live runtime and context, and the
//! bridge calls into the script.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use rquickjs::function::IntoArgs;
use rquickjs::{CatchResultExt, CaughtError, Context, Function, Runtime};
use serde_json::Value;
use tessera_protocol::response::LayoutErrorCode;

use super::{Failure, JS_HEAP_LIMIT, JS_STACK_LIMIT};

/// Installed before user code; exposes only `console.log` and the internal
/// bridge. `console.log` is intentionally a no-op: forwarding it to host
/// debug logging would write to the worker's JSON stdout channel.
const PRELUDE: &str = include_str!("prelude.js");

/// A loaded layout script plus its live QuickJS context.
pub(super) struct Session {
    // `context` must drop before `_runtime`.
    context: Context,
    _runtime: Runtime,
    deadline: Arc<Mutex<Instant>>,
    interrupted: Arc<AtomicBool>,
    pub(super) commands: Vec<String>,
    pub(super) initial_state: Option<Value>,
    pub(super) extends: Option<String>,
}

impl Session {
    pub(super) fn load(source: &str, expires_at: Instant) -> Result<Self, Failure> {
        let runtime = Runtime::new().map_err(|error| {
            Failure::new(
                LayoutErrorCode::Internal,
                format!("could not create QuickJS runtime: {error}"),
            )
        })?;
        runtime.set_memory_limit(JS_HEAP_LIMIT);
        runtime.set_max_stack_size(JS_STACK_LIMIT);

        let deadline = Arc::new(Mutex::new(expires_at));
        let interrupted = Arc::new(AtomicBool::new(false));
        let handler_deadline = Arc::clone(&deadline);
        let handler_flag = Arc::clone(&interrupted);
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let expired = Instant::now()
                >= *handler_deadline
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            if expired {
                handler_flag.store(true, Ordering::SeqCst);
            }
            expired
        })));

        let context = Context::full(&runtime).map_err(|error| {
            Failure::new(
                LayoutErrorCode::Internal,
                format!("could not create QuickJS context: {error}"),
            )
        })?;

        let (commands, initial_state, extends) = context.with(|ctx| {
            ctx.eval::<(), _>(PRELUDE)
                .catch(&ctx)
                .map_err(|error| classify(error, &interrupted))?;
            ctx.eval::<(), _>(source)
                .catch(&ctx)
                .map_err(|error| classify(error, &interrupted))?;
            let capture: Function = ctx.globals().get("__tessera_capture").map_err(|error| {
                Failure::new(
                    LayoutErrorCode::Internal,
                    format!("sandbox prelude is incomplete: {error}"),
                )
            })?;
            let description: String = capture
                .call(())
                .catch(&ctx)
                .map_err(|error| classify(error, &interrupted))?;
            parse_description(&description)
        })?;

        Ok(Self {
            context,
            _runtime: runtime,
            deadline,
            interrupted,
            commands,
            initial_state,
            extends,
        })
    }

    /// Installs the request's existing absolute deadline, without renewing it.
    pub(super) fn begin(&self, expires_at: Instant) {
        self.interrupted.store(false, Ordering::SeqCst);
        *self
            .deadline
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = expires_at;
    }

    /// Calls one `__tessera_*` bridge function of the prelude with `args`.
    ///
    /// A missing bridge is an internal failure; a JavaScript error is
    /// classified like every other script failure.
    pub(super) fn call<A>(&self, name: &str, args: A) -> Result<String, Failure>
    where
        A: for<'js> IntoArgs<'js>,
    {
        self.context.with(|ctx| {
            let function: Function = ctx.globals().get(name).map_err(|error| {
                Failure::new(
                    LayoutErrorCode::Internal,
                    format!("sandbox bridge is incomplete: {error}"),
                )
            })?;
            let result: String = function
                .call(args)
                .catch(&ctx)
                .map_err(|error| self.classify(error))?;
            // Nothing larger fits a response frame, and parsing it first would
            // amplify it several times over in `serde_json::Value`.
            if result.len() > tessera_protocol::frame::SIDECAR_MAX_FRAME_BYTES {
                return Err(Failure::new(
                    LayoutErrorCode::JsException,
                    format!(
                        "layout result of {} bytes exceeds the {} byte frame limit",
                        result.len(),
                        tessera_protocol::frame::SIDECAR_MAX_FRAME_BYTES
                    ),
                ));
            }
            Ok(result)
        })
    }

    fn classify(&self, error: CaughtError<'_>) -> Failure {
        classify(error, &self.interrupted)
    }
}

fn classify(error: CaughtError<'_>, interrupted: &AtomicBool) -> Failure {
    if interrupted.load(Ordering::SeqCst) {
        return Failure::deadline();
    }
    let message = match &error {
        CaughtError::Error(inner) => inner.to_string(),
        CaughtError::Exception(exception) => exception
            .message()
            .unwrap_or_else(|| "custom layout threw an exception".to_owned()),
        CaughtError::Value(value) => format!("custom layout threw a non-Error value: {value:?}"),
    };
    // QuickJS reports a full heap as an `InternalError("out of memory")`
    // (`JS_ThrowOutOfMemory`); rquickjs reports its own allocation failures as
    // `Error::Allocation`.
    let exhausted_heap = matches!(error, CaughtError::Error(rquickjs::Error::Allocation))
        || message == "out of memory";
    Failure {
        exhausted_heap,
        ..Failure::new(LayoutErrorCode::JsException, message)
    }
}

type Description = (Vec<String>, Option<Value>, Option<String>);

fn parse_description(description: &str) -> Result<Description, Failure> {
    let parsed: Value = serde_json::from_str(description).map_err(|error| {
        Failure::new(
            LayoutErrorCode::Internal,
            format!("sandbox described the layout incorrectly: {error}"),
        )
    })?;
    let commands = parsed
        .get("commands")
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .ok_or_else(|| {
            Failure::new(
                LayoutErrorCode::Internal,
                "sandbox description omitted the command list",
            )
        })?;
    let initial_state = parsed.get("initialState").cloned().filter(|v| !v.is_null());
    let extends = parsed
        .get("extends")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok((commands, initial_state, extends))
}
