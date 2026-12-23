// SPDX-License-Identifier: Elastic-2.0
//! The embedded MCP control port: the daemon-side job bridge and the listener thread.

#[cfg(unix)]
pub mod listener;
#[cfg(unix)]
mod port;

use std::pin::Pin;
use std::sync::mpsc::SyncSender;
use std::time::Duration;
use tessera_app::McpListenerPort;
use tessera_app::control::ControlJob;
use tessera_app::platform::LoopWaker;
use tessera_app::runtime::wakeup::WakeUnavailable;
use tessera_control::{Request, Response};
use tessera_core::timing::HEARTBEAT;
use tessera_mcp::port::{ControlPort, SessionChangeTopic};
use tessera_mcp::tools::ToolSpec;
use tokio::sync::{broadcast, oneshot};

/// The MCP listener of one session: a Unix socket, woken through `waker`.
#[cfg(unix)]
pub fn listener(waker: Result<LoopWaker, WakeUnavailable>) -> Box<dyn McpListenerPort> {
    Box::new(port::McpPort::new(waker))
}

/// Without Unix sockets there is no listener: the core's one, unsupported on this platform.
#[cfg(not(unix))]
pub fn listener(_waker: Result<LoopWaker, WakeUnavailable>) -> Box<dyn McpListenerPort> {
    Box::new(tessera_app::NoMcpListener::new(
        tessera_app::McpUnavailable::Platform,
    ))
}

/// Names the per-user runtime directory where the MCP socket lives, once per
/// process and before the session or the `mcp` subcommand names the socket.
pub fn install_runtime_dir() {
    tessera_mcp::ipc::install_runtime_dir(tessera_app::platform::runtime_dir());
}

/// The tools the MCP server serves, as the preferences list them for the user to allow.
pub fn tool_rows() -> impl Iterator<Item = tessera_ui::preferences::McpToolRow> {
    tessera_mcp::policy::grants().map(|grant| tessera_ui::preferences::McpToolRow {
        name: grant.name.to_owned(),
        mutates: grant.class == tessera_core::mcp::ToolClass::Mutate,
    })
}

/// How long past the job's deadline the MCP side waits for the tick to answer:
/// one loop heartbeat.
const REPLY_MARGIN: Duration = HEARTBEAT;

/// The MCP thread's handle on the daemon: queues a job and wakes the loop.
pub struct McpBridge {
    submit: Box<dyn Fn(ControlJob) -> Result<(), Full> + Send + Sync>,
    events: broadcast::Sender<SessionChangeTopic>,
}

/// The queue to the GLib tick is full: the job was refused at once and nothing
/// the loop holds was dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

impl McpBridge {
    pub fn new(queue: SyncSender<ControlJob>, waker: LoopWaker) -> Self {
        let (events, _) = broadcast::channel(32);
        Self {
            submit: Box::new(move |job| match queue.try_send(job) {
                Ok(()) => {
                    waker.wake();
                    Ok(())
                }
                Err(std::sync::mpsc::TrySendError::Full(_)) => Err(Full),
                // The loop is gone: the reply is dropped, which the timeout
                // below reads as "unavailable".
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => Ok(()),
            }),
            events,
        }
    }

    /// Returns a clone of the broadcast sender for session change topics.
    pub fn events_sender(&self) -> broadcast::Sender<SessionChangeTopic> {
        self.events.clone()
    }

    /// Publishes a session change topic to any active subscribers.
    pub fn notify_change(&self, topic: SessionChangeTopic) {
        let _ = self.events.send(topic);
    }
}

impl ControlPort for McpBridge {
    fn call(
        &self,
        _tool: Option<&'static ToolSpec>,
        request: Request,
        deadline: Duration,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        self.enqueue(request, deadline, None)
    }
    fn call_numbered(
        &self,
        _tool: &'static ToolSpec,
        request: Request,
        deadline: Duration,
        number: u64,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        self.enqueue(request, deadline, Some(number))
    }
    fn subscribe_events(&self) -> Option<broadcast::Receiver<SessionChangeTopic>> {
        Some(self.events.subscribe())
    }
}
impl McpBridge {
    fn enqueue(
        &self,
        request: Request,
        deadline: Duration,
        number: Option<u64>,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        let (reply, receiver) = oneshot::channel();
        let queued = (self.submit)(ControlJob {
            number,
            request,
            deadline,
            reply,
        });
        Box::pin(async move {
            match queued {
                Ok(()) => match tokio::time::timeout(deadline + REPLY_MARGIN, receiver).await {
                    Ok(Ok(response)) => response,
                    // A dropped reply (the daemon is shutting down) and a
                    // missed tick both end as "unavailable", never as a
                    // made-up answer.
                    _ => Response::Unavailable,
                },
                // Refused at once: the queue was full or the loop is gone, so
                // the caller is told rather than waiting out the deadline.
                Err(Full) => Response::Busy,
            }
        })
    }
}

/// The bridge serves only the Unix listener, and only Unix has a wake channel.
#[cfg(all(test, unix))]
mod tests {
    use tessera_mcp::port::{ControlPort, SessionChangeTopic};

    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn subscribe_events_receives_notified_topics() {
        let (tx, _rx) = sync_channel(4);
        let (waker, _rx_wake) = tessera_app::platform::wake_channel().expect("wake channel");
        let bridge = McpBridge::new(tx, waker);
        let mut sub = bridge.subscribe_events().expect("event feed");
        bridge.notify_change(SessionChangeTopic::State);
        bridge.notify_change(SessionChangeTopic::Rules);
        assert_eq!(sub.try_recv().unwrap(), SessionChangeTopic::State);
        assert_eq!(sub.try_recv().unwrap(), SessionChangeTopic::Rules);
    }
}
