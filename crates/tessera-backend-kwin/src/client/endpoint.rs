// SPDX-License-Identifier: GPL-3.0-or-later
//! The script endpoint this client serves: the bus connection that holds the name, how it is
//! served again after the bus closed it, and how a quit gives it up.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use async_io::Timer;
use futures_lite::future;
use tessera_backend::link::{DialFailure, Redial, RedialPace};
use tessera_backend::timing::{LINK_DIAL_LIMIT, SCRIPT_FAREWELL};

use super::KWinIpcClient;
use crate::adapter::KWIN_WAYLAND_SLUG;
use crate::error::KWinIpcError;
use crate::protocol::{BUS_NAME, OBJECT_PATH};
use crate::service::{KWinService, close_session};

/// Names the bus the endpoint is served on; asked again for each new connection.
pub type BusBuilder = fn() -> zbus::connection::Builder<'static>;

/// The endpoint of a client: nothing until it is served, and nothing again once it was given up.
#[derive(Default)]
pub(super) struct Endpoint {
    served: Mutex<Option<Served>>,
    pace: RedialPace,
}

struct Served {
    bus: BusBuilder,
    /// Kept beside the state of the service and never in it: the service lives in the connection.
    connection: zbus::Connection,
    /// Ends the thread that waits for the loss, so its copy of the connection keeps nothing open.
    _watched: async_channel::Sender<()>,
}

impl Endpoint {
    fn served(&self) -> MutexGuard<'_, Option<Served>> {
        self.served.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether the endpoint was served and its connection has ended.
    pub(super) fn is_lost(&self) -> bool {
        self.served()
            .as_ref()
            .is_some_and(|served| served.connection.is_closed())
    }
}

impl KWinIpcClient {
    /// Claims [`BUS_NAME`] on `bus` and serves the script endpoint there. The client holds the
    /// connection until [`Self::leave`]; the one returned is a copy.
    ///
    /// A name another peer already owns fails with [`KWinIpcError::NameTaken`]: the KWin script
    /// cannot tell who owns the name (its `callDBus` returns no sender and the script holds no
    /// secret a same-user process could not read from the installed script), so it would talk to
    /// that peer instead of this daemon, and the only defence is that the daemon claims the name
    /// first and reports a squatter loudly. Residual risk: a same-user process that owns the name
    /// while the daemon is down is served the window inventory (titles, application ids, frames,
    /// workspaces) and can drive the script's closed operation set. The name is requested without
    /// `AllowReplacement` and without `ReplaceExisting` (zbus defaults to both), so neither can a
    /// peer take the name from the running daemon nor does the daemon take it from one.
    pub fn serve(&self, bus: BusBuilder) -> Result<zbus::Connection, KWinIpcError> {
        self.shared.ensure_wake_pipe()?;
        let connection = future::block_on(self.claim(bus))?;
        *self.endpoint.served() = Some(self.watched(bus, connection.clone()));
        Ok(connection)
    }

    async fn claim(&self, bus: BusBuilder) -> Result<zbus::Connection, KWinIpcError> {
        bus()
            .allow_name_replacements(false)
            .replace_existing_names(false)
            .name(BUS_NAME)
            .serve_at(OBJECT_PATH, KWinService::new(Arc::clone(&self.shared)))
            .build()
            .await
            .map_err(|error| match error {
                zbus::Error::NameTaken => KWinIpcError::NameTaken,
                other => KWinIpcError::Bus(other.to_string()),
            })
    }

    /// `connection` as the served one, with a thread that wakes the session when it ends.
    fn watched(&self, bus: BusBuilder, connection: zbus::Connection) -> Served {
        let (watched, given_up) = async_channel::bounded::<()>(1);
        let (shared, watching) = (Arc::clone(&self.shared), connection.clone());
        std::thread::spawn(move || {
            future::block_on(future::or(watching.closed(), async {
                let _ = given_up.recv().await;
            }));
            shared.wake();
        });
        Served {
            bus,
            connection,
            _watched: watched,
        }
    }

    /// Serves the endpoint again when its connection has ended: at most one attempt per call, at
    /// the pace of [`RedialPace`]. Gives why it is still not served. The script finds the new
    /// connection with its own `Hello`.
    pub(crate) fn keep_served(&self) -> Option<String> {
        let mut endpoint = self.endpoint.served();
        let served = endpoint
            .as_mut()
            .filter(|served| served.connection.is_closed())?;
        close_session(&mut self.shared.state());
        let bus = served.bus;
        let ended = served.connection.clone();
        let dial = || {
            // A connection that ended on a read error keeps its socket open, and the bus then
            // still counts it as the owner of the name.
            let claim = async {
                let _ = ended.close().await;
                self.claim(bus).await
            };
            future::block_on(future::or(claim, async {
                Timer::after(LINK_DIAL_LIMIT).await;
                Err(KWinIpcError::Timeout)
            }))
        };
        let connection =
            match self
                .endpoint
                .pace
                .dial(self.shared.clock.as_ref(), dial, dial_failure)
            {
                Redial::Connected(connection) => connection,
                Redial::Down { detail, .. } => return Some(detail),
            };
        *served = self.watched(bus, connection.clone());
        drop(endpoint);
        let follows_layout = self.shared.state().bus.is_some();
        if follows_layout {
            self.follow_layout(connection);
        }
        tessera_backend::trace::log_event_detail(
            KWIN_WAYLAND_SLUG,
            &format_args!("the script endpoint is served again after its bus connection ended"),
        );
        None
    }

    /// While the endpoint is lost, the instant of the next attempt to serve it.
    pub(crate) fn serve_again_at(&self) -> Option<Instant> {
        self.endpoint
            .is_lost()
            .then(|| self.endpoint.pace.due(self.shared.clock.now()))
    }

    /// Ends the script session for good and closes the connection of [`Self::serve`], which is not
    /// served again.
    ///
    /// The script hears nothing of a call that fails, and then keeps its session until the
    /// liveness window ends. So the call it has open, or the next one it makes, is refused before
    /// the connection closes. A script that makes none within [`SCRIPT_FAREWELL`] is not waited for.
    pub fn leave(&self) {
        let served = self.endpoint.served().take();
        {
            let mut state = self.shared.state();
            state.leaving = true;
            if state.session.is_some() {
                close_session(&mut state);
                let _ = self
                    .shared
                    .heard
                    .wait_timeout_while(state, SCRIPT_FAREWELL, |state| !state.dismissed);
            }
        }
        if let Some(connection) = served.map(|served| served.connection) {
            future::block_on(future::or(connection.graceful_shutdown(), async {
                Timer::after(SCRIPT_FAREWELL).await;
            }));
        }
    }

    /// Whether this process serves the script endpoint, also while its connection is lost.
    pub fn serves_endpoint(&self) -> bool {
        self.endpoint.served().is_some()
    }

    /// The connection that serves the endpoint.
    pub(crate) fn served_connection(&self) -> Option<zbus::Connection> {
        self.endpoint
            .served()
            .as_ref()
            .map(|served| served.connection.clone())
    }
}

/// What an attempt that failed means for the pace of the next one. The name may be free later, so
/// a taken one is tried again like any other.
fn dial_failure(error: &KWinIpcError) -> DialFailure {
    match error {
        KWinIpcError::NameTaken => DialFailure::Contended,
        KWinIpcError::Timeout => DialFailure::Timeout,
        _ => DialFailure::Io,
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;

    use tessera_backend::registry::{ObservationStage, SessionDriver};
    use zbus::connection::Builder;

    use super::*;
    use crate::KWinSessionDriver;

    std::thread_local! {
        static SILENT_BUS: std::cell::RefCell<Option<UnixStream>> = const {
            std::cell::RefCell::new(None)
        };
    }

    /// A bus whose silent peer stays owned by the test thread.
    fn silent_bus() -> Builder<'static> {
        SILENT_BUS.with_borrow_mut(|stream| Builder::unix_stream(stream.take().unwrap()))
    }

    /// A connection that worked and has ended.
    fn ended_connection() -> zbus::Connection {
        let (ours, theirs) = UnixStream::pair().unwrap();
        future::block_on(async {
            let peer = Builder::unix_stream(theirs)
                .server(zbus::Guid::generate())
                .p2p()
                .build();
            let (_peer, bus) = future::try_zip(peer, Builder::unix_stream(ours).p2p().build())
                .await
                .unwrap();
            bus.clone().close().await.unwrap();
            bus
        })
    }

    #[test]
    fn a_silent_bus_holds_the_tick_no_longer_than_the_dial_limit() {
        let client = Arc::new(KWinIpcClient::new());
        *client.endpoint.served() = Some(client.watched(silent_bus, ended_connection()));
        assert!(client.endpoint.is_lost());

        let (ours, theirs) = UnixStream::pair().unwrap();
        let (ended, tick) = std::sync::mpsc::channel();
        let tick = std::thread::scope(|scope| {
            let worker = scope.spawn(move || {
                SILENT_BUS.with_borrow_mut(|stream| *stream = Some(ours));
                let _ = ended.send(KWinSessionDriver::new(client).tick());
            });
            let received = tick.recv_timeout(LINK_DIAL_LIMIT * 3);
            // Release a blocked authentication read before joining, even if the dial limit failed.
            let shutdown = theirs.shutdown(std::net::Shutdown::Both);
            worker.join().expect("the tick worker finishes");
            shutdown.expect("the silent peer closes");
            received
        })
        .expect("a silent bus held the tick")
        .expect("a lost bus never fails the tick");

        let told = tick
            .failures
            .iter()
            .find(|failure| failure.stage == ObservationStage::Integration)
            .map(|failure| failure.detail.clone());
        assert_eq!(told, Some(KWinIpcError::Timeout.to_string()));
    }

    #[test]
    fn a_wake_pipe_alone_does_not_count_as_serving() {
        let client = KWinIpcClient::new();
        assert!(!client.serves_endpoint());
        assert!(client.wake_fd().is_some());
        assert!(!client.serves_endpoint());
        assert_eq!(client.serve_again_at(), None);
    }
}
