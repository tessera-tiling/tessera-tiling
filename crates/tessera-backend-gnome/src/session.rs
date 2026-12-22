// SPDX-License-Identifier: GPL-3.0-or-later
//! Session driver and BackendFactory adapter implementation for GNOME Shell Wayland.
#[cfg(unix)]
use std::collections::HashSet;
use std::os::fd::BorrowedFd;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use crate::connector::{Redial, Redialer};

use crate::client::bridge::GnomeBridgeClient;
use crate::client::{GnomeIpcClient, GnomeWakePipe};
use crate::error::read_error;
use crate::hotkeys::HotkeyBook;
use tessera_backend::facets::{
    ConflictDetection, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, OutputId,
    OutputInfo, WindowMetadata,
};
use tessera_backend::operation::{Clock, OperationResult, SystemClock};
#[cfg(test)]
use tessera_backend::registry::BackendFactory;
use tessera_backend::registry::{
    BackendError, BackendEvent, BackendTick, ObservationFailure, ObservationStage,
};
use tessera_backend::{BackendOperation, unknown_output};
use tessera_backend_bridge::{BridgeSessionCore, BridgeSessionDriver, CompositorPlatform};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, RationalScale, Rect, Rotation};
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::WindowId;

mod platform;

/// Locks the client. A poisoned lock means a panic interrupted an exchange, so
/// the stream may still hold a stale reply: drop the connection and clear the
/// poison instead of reusing it. The session then reports itself unavailable
/// until it reconnects.
pub(crate) fn lock_client(client: &Mutex<GnomeIpcClient>) -> MutexGuard<'_, GnomeIpcClient> {
    client.lock().unwrap_or_else(|poisoned| {
        let mut guard = poisoned.into_inner();
        guard.disconnect();
        client.clear_poison();
        guard
    })
}

/// What GNOME adds to the shared bridge driver: the link to the extension and its redial, the
/// grabs it holds, the drags it sees and the outputs it reads.
pub struct GnomePlatform {
    pub(crate) client: Arc<Mutex<GnomeIpcClient>>,
    wake_pipe: Arc<GnomeWakePipe>,
    /// Finds the extension again once it is lost; `None` leaves a lost session lost.
    redial: Option<Arc<Redialer>>,
    /// True from the first tick that saw the extension gone until a dial succeeds.
    suspended: AtomicBool,
    /// True while cached outputs come from a successful snapshot and no output/session event was
    /// drained since. Output queries refetch only when this cache is stale.
    outputs_fresh: Arc<AtomicBool>,
    /// The global shortcuts grabbed through the extension, and the ones to grab again on a new connection.
    pub(crate) hotkeys: Arc<HotkeyBook>,
    /// The windows the user is moving with the pointer, from the Shell's grab begin to its end.
    held: Arc<Mutex<tessera_backend::HeldDrags>>,
    /// Monotonic clock for redial backoff and operation timestamps.
    clock: Arc<dyn Clock>,
}

/// The session driver backed by the GNOME IPC client.
pub type GnomeSessionDriver = BridgeSessionDriver<GnomePlatform>;

impl From<Arc<Mutex<GnomeIpcClient>>> for GnomePlatform {
    fn from(client: Arc<Mutex<GnomeIpcClient>>) -> Self {
        Self::new(client)
    }
}

impl GnomePlatform {
    pub fn new(client: Arc<Mutex<GnomeIpcClient>>) -> Self {
        let wake_pipe = lock_client(&client).wake_pipe();
        Self {
            client,
            wake_pipe,
            redial: None,
            suspended: AtomicBool::new(false),
            outputs_fresh: Arc::new(AtomicBool::new(false)),
            hotkeys: Arc::new(HotkeyBook::default()),
            held: Arc::new(Mutex::default()),
            clock: Arc::new(SystemClock),
        }
    }

    /// Makes the driver find the extension again after it is lost; see [`SessionDriver::tick`].
    #[must_use]
    pub fn with_redial(mut self, redial: Option<Arc<Redialer>>) -> Self {
        self.redial = redial;
        self
    }

    /// Injects the monotonic clock used for redial backoff and operation timestamps.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    fn held(&self) -> MutexGuard<'_, tessera_backend::HeldDrags> {
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The locked client with its output cache refreshed when a snapshot has not just read it.
    fn fresh_outputs(&self) -> Result<MutexGuard<'_, GnomeIpcClient>, BackendError> {
        let mut client = lock_client(&self.client);
        if !self.outputs_fresh.load(Ordering::Acquire) {
            client
                .fetch_outputs()
                .map_err(|error| read_error("outputs", error))?;
        }
        Ok(client)
    }

    /// Brings the link to the extension up for this tick, dialing once if it is gone. The first
    /// loss of an outage tells the app the session is gone (into `events`) before any dial.
    fn relink(
        &self,
        redial: &Redialer,
        core: &BridgeSessionCore<GnomeBridgeClient>,
        events: &mut Vec<BackendEvent>,
    ) -> Link {
        let mut client = lock_client(&self.client);
        if client.is_connected() {
            return Link::Live;
        }
        let gone = session_epoch(client.epoch());
        let first_loss = !self.suspended.swap(true, Ordering::AcqRel);
        if first_loss {
            // The drag-ended that would release a held window cannot come now.
            self.held().clear();
        }
        // The event drain usually announced this loss already; the core announces it once.
        events.extend(core.announce_link_loss(gone));
        match redial.redial(&mut client, self.clock.now()) {
            Redial::Connected { epoch } => {
                core.link_restored();
                core.snapshot_cache().clear();
                self.outputs_fresh.store(false, Ordering::Release);
                self.suspended.store(false, Ordering::Release);
                tessera_backend::trace::log_integration_restored(
                    crate::adapter::GNOME_WAYLAND_SLUG,
                    &format_args!(
                        "the GNOME extension is back; reading its snapshot epoch={}",
                        epoch
                    ),
                );
                Link::Reconnected
            }
            Redial::Down { detail, .. } => {
                drop(client);
                core.snapshot_cache().clear();
                self.outputs_fresh.store(false, Ordering::Release);
                if first_loss {
                    tessera_backend::trace::log_lost_integration(
                        crate::adapter::GNOME_WAYLAND_SLUG,
                        &format_args!(
                            "the GNOME extension is gone; redialing it detail={}",
                            detail
                        ),
                    );
                }
                Link::Down(ObservationFailure {
                    stage: ObservationStage::Integration,
                    detail,
                })
            }
        }
    }
}

/// The extension's epoch as the app's; the peer may assign `0`.
pub(crate) fn session_epoch(wire: u64) -> SessionEpoch {
    SessionEpoch::from_raw(wire).unwrap_or(SessionEpoch::initial())
}

/// Where the link to the extension stands once a tick has tried to bring it up.
enum Link {
    /// Connected all along.
    Live,
    /// Dialed again and handshaken this tick: the old connection's grabs are gone.
    Reconnected,
    /// Still gone; the failure to report in place of an observation.
    Down(ObservationFailure),
}

#[cfg(test)]
mod clock_tests {
    use super::*;
    use crate::adapter::GnomeWaylandAdapter;
    use crate::connector::{GnomeConnector, socket_path};
    use crate::transport::DefaultPeerVerifier;
    use std::time::Duration;
    use tessera_backend_test_support::FakeClock;

    #[test]
    fn relink_uses_injected_clock_for_redial_backoff() {
        let dir = tempfile::tempdir().expect("tempdir");
        let redialer = Redialer::new(
            GnomeConnector::new(socket_path(dir.path()), 0),
            DefaultPeerVerifier,
        );
        let clock = Arc::new(FakeClock::new());
        // Move the fake clock far ahead of wall-clock Instant::now() so any
        // accidental Instant::now() call would produce an earlier deadline.
        clock.advance(Duration::from_secs(60));
        let base = clock.now();

        let adapter = GnomeWaylandAdapter::new()
            .with_redial(redialer)
            .with_clock(Arc::clone(&clock) as Arc<dyn Clock>);
        let driver = adapter.open_inspection().expect("inspection driver");

        // Backoff: 0ms, 0ms, 100ms.
        let _ = driver.tick().expect("tick 1");
        let _ = driver.tick().expect("tick 2");
        let _ = driver.tick().expect("tick 3");
        assert_eq!(
            driver.next_deadline(),
            Some(base + Duration::from_millis(100)),
            "relink must stamp redial backoff with the injected clock"
        );

        // Advancing less than 100ms does not admit another dial.
        clock.advance(Duration::from_millis(50));
        let _ = driver.tick().expect("tick 4 (gated)");
        assert_eq!(
            driver.next_deadline(),
            Some(base + Duration::from_millis(100))
        );

        // Reaching the deadline admits the next dial and doubles backoff to 200ms.
        clock.advance(Duration::from_millis(50));
        let _ = driver.tick().expect("tick 5");
        assert_eq!(
            driver.next_deadline(),
            Some(base + Duration::from_millis(300))
        );
    }
}
