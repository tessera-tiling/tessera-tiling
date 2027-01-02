// SPDX-License-Identifier: Elastic-2.0
//! The MCP server's port to the daemon. The request and answer vocabulary is the
//! daemon's control contract (`tessera-control`); this module adds only how the
//! server reaches the daemon and the change topics it follows.

use std::pin::Pin;
use std::time::Duration;

use tessera_control::{Request, Response};

use crate::tools::ToolSpec;

/// A session-state topic that subscribers can watch for updates.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SessionChangeTopic {
    State,
    Rules,
    Config,
}

/// Implemented by the daemon. The returned future resolves when the GLib
/// thread answers or `deadline` passes; it never blocks the GLib thread.
pub trait ControlPort: Send + Sync + 'static {
    /// `tool` is the tool the policy admitted (`None` for a read that has no
    /// tool, such as a resource). The daemon re-checks it before applying,
    /// because a queued job outlives a policy revoke; an implementer cannot
    /// ignore it by relying on a default.
    fn call(
        &self,
        tool: Option<&'static ToolSpec>,
        request: Request,
        deadline: Duration,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>>;

    /// Carries the display correlation number only on the in-process bridge.
    fn call_numbered(
        &self,
        tool: &'static ToolSpec,
        request: Request,
        deadline: Duration,
        _number: u64,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        self.call(Some(tool), request, deadline)
    }
    /// Subscribes to session change notifications when the daemon provides an event feed.
    fn subscribe_events(&self) -> Option<tokio::sync::broadcast::Receiver<SessionChangeTopic>> {
        None
    }
}
