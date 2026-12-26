// SPDX-License-Identifier: Elastic-2.0
use super::{CallToolResult, Value};

/// `confirmed`/`no_change`/... for mutations, `ok` for reads, `rejected` for errors.
pub(super) fn outcome_label(result: &CallToolResult) -> &str {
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

use super::{AUDIT_TARGET, Instant, TesseraServer};
impl TesseraServer {
    /// One line per call: who, which tool, how it ended. Never the arguments,
    /// never a title (CONVENTIONS: logs carry ids, not user text).
    pub(in crate::server) fn audit_tool(&self, tool: &str, outcome: &str, started: Instant) {
        tracing::info!(
            target: AUDIT_TARGET,
            tool = %tool,
            outcome = %outcome,
            pid = self.peer_pid.unwrap_or(0),
            duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        );
    }

    pub(in crate::server) fn audit_resource(
        &self,
        resource: &str,
        outcome: &str,
        started: Instant,
    ) {
        tracing::info!(
            target: AUDIT_TARGET,
            resource = %resource,
            outcome = %outcome,
            pid = self.peer_pid.unwrap_or(0),
            duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
        );
    }
}
