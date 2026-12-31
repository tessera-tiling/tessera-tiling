// SPDX-License-Identifier: GPL-3.0-or-later
//! `KWinWaylandAdapter`: the KWin Wayland `BackendFactory`, its probe and the sessions it opens.

use crate::client::{BusBuilder, KWinIpcClient};
use crate::error::KWinIpcError;
use crate::integrity::{inspect_installed, installed_main_js};
use crate::session::KWinSessionDriver;
use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::sync::Arc;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::registry::{
    BackendError, BackendFactory, BackendSlug, Probe, SessionDriver, SessionFacts,
    UnavailableReason,
};

/// The adapter factory for KWin Wayland.
#[derive(Clone, Default)]
pub struct KWinWaylandAdapter {
    client: Arc<KWinIpcClient>,
    /// `$XDG_DATA_HOME` the script was installed under, to compare it with the shipped
    /// `main.js`; `None` skips the drift check.
    data_home: Option<PathBuf>,
}

impl KWinWaylandAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reports a connected script whose installed copy under `data_home` is not the shipped
    /// `main.js` as degraded. Read-only: the installation is never touched.
    pub fn with_data_home(mut self, data_home: impl Into<PathBuf>) -> Self {
        self.data_home = Some(data_home.into());
        self
    }

    /// Tells `sink` of every refused `Hello`, so the daemon can log the cause in the user's
    /// language: this crate has no localization of its own.
    pub fn with_hello_refusal_sink(self, sink: crate::service::HelloRefusalSink) -> Self {
        self.client.set_hello_refusal_sink(sink);
        self
    }

    /// Builds an adapter whose peer gate is `origin` (the daemon installs the owner-process
    /// gate; without this the gate is [`crate::UnverifiableOrigin`] and no peer is admitted).
    pub fn with_origin(origin: Arc<dyn crate::PeerOrigin>) -> Self {
        Self::with_client(Arc::new(KWinIpcClient::with_origin(
            crate::Timeouts::default(),
            origin,
        )))
    }

    /// Builds an adapter sharing `client`, for tests and harnesses.
    pub fn with_client(client: Arc<KWinIpcClient>) -> Self {
        Self {
            client,
            data_home: None,
        }
    }

    /// Serves the script endpoint on `bus`; see [`KWinIpcClient::serve`].
    pub fn serve(&self, bus: BusBuilder) -> Result<zbus::Connection, KWinIpcError> {
        self.client.serve(bus)
    }

    /// See [`KWinIpcClient::serves_endpoint`].
    pub fn serves_endpoint(&self) -> bool {
        self.client.serves_endpoint()
    }

    /// See [`KWinIpcClient::follow_layout`].
    pub fn follow_layout(&self, bus: zbus::Connection) {
        self.client.follow_layout(bus);
    }

    /// See [`KWinIpcClient::wake_script`]; a process that serves no endpoint wakes nothing.
    pub fn wake_script(
        &self,
        chord: &tessera_backend::facets::KeyChord,
    ) -> Result<bool, zbus::Error> {
        self.client
            .served_connection()
            .map_or(Ok(false), |bus| self.client.wake_script(&bus, chord))
    }
    /// Ends the script session and the service of [`Self::serve`]; see [`KWinIpcClient::leave`].
    pub fn leave(&self) {
        self.client.leave();
    }

    /// Borrows the read end of the wakeup pipe for polling.
    pub fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        self.client.wake_fd()
    }

    /// Drains the wakeup pipe.
    pub fn reset_refusal(&self) {
        self.client.reset_refusal();
    }
    pub fn hello_refused(&self) -> bool {
        self.client.last_refused_hello().is_some()
    }
    pub fn drain_wake(&self) {
        self.client.drain_wake();
    }
}

/// The slug of the KWin Wayland adapter.
pub const KWIN_WAYLAND_SLUG: BackendSlug = BackendSlug::new("kwin_wayland");

impl BackendFactory for KWinWaylandAdapter {
    fn id(&self) -> BackendSlug {
        KWIN_WAYLAND_SLUG
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["kwin", "kde", "plasma", "kwin_wayland"]
    }

    fn primary_identity_field(&self) -> tessera_core::IdentityField {
        tessera_core::IdentityField::AppId
    }

    fn package(&self) -> Option<&dyn tessera_backend::package::CompositorPackage> {
        Some(&crate::contracts::KwinCompositorPackage)
    }

    fn serves(&self, session: &SessionFacts<'_>) -> bool {
        session.serves_kwin()
    }

    fn probe(&self) -> Probe {
        if !self.client.is_connected() {
            let reason = match self.client.last_refused_hello() {
                Some(crate::service::HelloRefusal::Incompatible(detail)) => {
                    UnavailableReason::IntegrationIncompatible {
                        kind: tessera_backend::IntegrationKind::CompositorScript,
                        detail,
                    }
                }
                Some(crate::service::HelloRefusal::Unverified(detail)) => {
                    UnavailableReason::PeerUnverified {
                        kind: tessera_backend::IntegrationKind::CompositorScript,
                        detail,
                    }
                }
                None => UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript,
                },
            };
            return Probe::unavailable(reason);
        }
        let operations = self.client.announced_operations();
        // The pick is KWin's own query, not a script command: it is offered when KWin serves it.
        let operations = if self.client.can_pick() {
            operations.with(BackendOperation::WindowPick)
        } else {
            operations
        };
        let drift = self.data_home.as_ref().and_then(|home| {
            inspect_installed(&installed_main_js(home), crate::package::main_js()).degraded_reason()
        });
        Probe::available_with(operations, drift)
    }

    /// What the dump reports: this process's own script session when it has one, else what the
    /// daemon serving the endpoint says its script announced. With no daemon, or a daemon with no
    /// script, it is the plain probe (the script is absent). Selection never calls this.
    fn probe_inspection(&self) -> Probe {
        let own = self.probe();
        if own.is_available() {
            return own;
        }
        self.inspection_client()
            .inspected_operations()
            .and_then(Result::ok)
            .and_then(tessera_backend::registry::remote_inventory_probe)
            .unwrap_or(own)
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        if let Some(reason) = probe.reason() {
            return Err(BackendError::UnavailableBackend {
                id: self.id(),
                reason: reason.clone(),
            });
        }
        Ok(Box::new(KWinSessionDriver::new(Arc::clone(&self.client))))
    }

    /// The dump must name the backend and its support tier even where
    /// the script is not connected, so the session opens regardless of the
    /// probe. `collect_debug_info` degrades the inventory fields; the driver
    /// itself reports unsupported operations. A process whose own script endpoint
    /// is not connected (a `debug` command next to the running daemon) reads the
    /// daemon's inventory through `Inspect` instead; with no session bus or no
    /// daemon its snapshot reports the script absent.
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(KWinSessionDriver::new(self.inspection_client())))
    }
}

impl KWinWaylandAdapter {
    /// The client a dump reads through: this adapter's own while its script is connected, it
    /// already inspects or it serves the script endpoint itself (the daemon: it redials its own
    /// script, not another daemon), else one that reads the running daemon over the session bus.
    fn inspection_client(&self) -> Arc<KWinIpcClient> {
        if self.client.is_connected()
            || self.client.is_inspecting()
            || self.client.serves_endpoint()
        {
            return Arc::clone(&self.client);
        }
        KWinIpcClient::inspecting_session()
            .map(Arc::new)
            .unwrap_or_else(|error| {
                tessera_backend::trace::log_event_detail(
                    crate::adapter::KWIN_WAYLAND_SLUG,
                    &format_args!(
                        "the session bus is unreachable for the KWin inspection error={}",
                        error
                    ),
                );
                Arc::clone(&self.client)
            })
    }
}

/// The refusal of a script that is absent, silent or not yet connected.
pub(crate) const fn script_absent() -> UnavailableReason {
    UnavailableReason::IntegrationAbsent {
        kind: tessera_backend::IntegrationKind::CompositorScript,
    }
}

#[cfg(test)]
mod poison_tests {
    use super::*;
    use tessera_backend::{BackendFactory, UnavailableReason};

    #[test]
    fn a_poisoned_client_is_discarded_and_reported_unavailable() {
        let adapter = KWinWaylandAdapter::new();
        adapter.client.poison_for_test();
        assert!(adapter.client.is_poisoned());

        let probe = adapter.probe();
        assert!(
            matches!(
                probe.reason(),
                Some(UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::CompositorScript
                })
            ),
            "a poisoned connection is reported unavailable"
        );
        assert!(!adapter.client.is_poisoned(), "recovery clears the poison");
    }
}

#[cfg(test)]
mod serve_tests {
    use super::*;
    use tessera_backend::{BackendFactory, SessionFacts};

    #[test]
    fn the_factory_serves_a_kde_wayland_session_and_no_other_desktop() {
        let factory = KWinWaylandAdapter::new();
        let kde = SessionFacts::default()
            .with_desktop(Some("KDE"))
            .with_session_type(Some("wayland"));
        assert!(factory.serves(&kde));
        assert!(factory.serves(&kde.with_desktop(Some("ubuntu:KDE"))));
        assert!(!factory.serves(&kde.with_session_type(Some("x11"))));
        assert!(!factory.serves(&kde.with_desktop(Some("GNOME"))));
        assert!(
            !factory.serves(&SessionFacts::default().with_session_type(Some("wayland"))),
            "an unknown desktop does not claim a compositor script"
        );
    }
}
