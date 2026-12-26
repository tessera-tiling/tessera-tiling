// SPDX-License-Identifier: Elastic-2.0
//! The connection's transport: frame cap, handshake and idle deadlines, and
//! the loop that serves one peer.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use rmcp::ServiceExt;
use rmcp::transport::async_rw::AsyncRwTransport;
use tokio::io::{AsyncRead, ReadBuf};
use tokio::time::{Instant as TokioInstant, Sleep};

use super::{ServerError, TesseraServer};

/// Largest JSON-RPC line the transport accepts; longer lines are dropped.
pub const MAX_FRAME_BYTES: usize = 1 << 20;

/// How long a peer has to complete the handshake before its slot is freed.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// How long a connection may go without sending a byte before it is closed.
pub const IDLE_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// Where the rate limiter reads the time from.
pub type Clock = fn() -> TokioInstant;

/// The connection deadlines; injectable so tests need not wait for the defaults.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub handshake: Duration,
    pub idle: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            handshake: HANDSHAKE_TIMEOUT,
            idle: IDLE_TIMEOUT,
        }
    }
}

/// When the connection last made a request, and whether it listens for changes. Shared between
/// the handlers, which record it, and the transport, which reads it to decide that a session
/// that asks for nothing is gone.
#[derive(Clone)]
pub struct Activity(Arc<std::sync::Mutex<Asked>>);

struct Asked {
    last: TokioInstant,
    /// The open subscriptions.
    listening: usize,
}

/// One open subscription: until it is dropped, silence does not end the connection.
pub(super) struct Listening(Activity);

impl Drop for Listening {
    fn drop(&mut self) {
        let mut asked = self.0.asked();
        asked.listening -= 1;
        asked.last = TokioInstant::now();
    }
}

impl Activity {
    pub(super) fn new() -> Self {
        Self(Arc::new(std::sync::Mutex::new(Asked {
            last: TokioInstant::now(),
            listening: 0,
        })))
    }

    fn asked(&self) -> std::sync::MutexGuard<'_, Asked> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn touch(&self) {
        self.asked().last = TokioInstant::now();
    }

    pub(super) fn listen(&self) -> Listening {
        self.asked().listening += 1;
        Listening(self.clone())
    }

    /// When the connection last made a request the server recognises.
    pub fn last(&self) -> TokioInstant {
        self.asked().last
    }

    /// The moment from which silence counts: now, while the connection listens.
    fn silent_since(&self) -> TokioInstant {
        let asked = self.asked();
        if asked.listening > 0 {
            TokioInstant::now()
        } else {
            asked.last
        }
    }
}

/// Fails a read with `TimedOut` once `idle` passes since the connection's last
/// request, unless it listens for changes: an agent that waits for a notice has nothing to ask,
/// and the listener takes the slot of the idlest connection when another one needs it.
/// The transport then closes and `serve` returns. Bytes alone never
/// extend the deadline, so a peer that trickles input without ever asking for
/// anything cannot hold its slot.
struct IdleRead<R> {
    inner: R,
    idle: Duration,
    activity: Activity,
    deadline: Pin<Box<Sleep>>,
}

impl<R> IdleRead<R> {
    /// Moves the deadline to `idle` after the silence began; true when it moved.
    fn refresh(&mut self) -> bool {
        let wanted = self.activity.silent_since() + self.idle;
        if wanted == self.deadline.deadline() {
            return false;
        }
        self.deadline.as_mut().reset(wanted);
        true
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for IdleRead<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = &mut *self;
        this.refresh();
        if this.deadline.is_elapsed() {
            return Poll::Ready(Err(io::ErrorKind::TimedOut.into()));
        }
        match Pin::new(&mut this.inner).poll_read(cx, buf) {
            Poll::Ready(read) => Poll::Ready(read),
            Poll::Pending => {
                // Registers the deadline's waker; a request made meanwhile moves
                // the deadline, which is re-armed before the verdict.
                while this.deadline.as_mut().poll(cx).is_ready() {
                    if !this.refresh() {
                        return Poll::Ready(Err(io::ErrorKind::TimedOut.into()));
                    }
                }
                Poll::Pending
            }
        }
    }
}

/// Serves one connection until the peer closes it, or until it misses a
/// deadline in `timeouts`.
pub async fn serve<R, W>(
    server: TesseraServer,
    read: R,
    write: W,
    timeouts: Timeouts,
) -> Result<(), ServerError>
where
    R: AsyncRead + Send + Unpin + 'static,
    W: tokio::io::AsyncWrite + Send + Unpin + 'static,
{
    let activity = server.activity();
    activity.touch();
    let read = IdleRead {
        inner: read,
        idle: timeouts.idle,
        activity,
        deadline: Box::pin(tokio::time::sleep(timeouts.idle)),
    };
    let transport = AsyncRwTransport::new_server(read, write).with_max_line_length(MAX_FRAME_BYTES);
    let running = tokio::time::timeout(timeouts.handshake, server.serve(transport))
        .await
        .map_err(|_| ServerError::Handshake("timed out".into()))?
        .map_err(|e| ServerError::Handshake(e.to_string()))?;
    running
        .waiting()
        .await
        .map(drop)
        .map_err(|e| ServerError::Session(e.to_string()))
}
