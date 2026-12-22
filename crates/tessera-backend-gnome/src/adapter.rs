// SPDX-License-Identifier: GPL-3.0-or-later
//! `GnomeWaylandAdapter`: the GNOME Shell Wayland `BackendFactory`, its probe and the sessions it opens.

use crate::client::GnomeIpcClient;
use crate::connector::Redialer;
use crate::error::GnomeIpcError;
use crate::integrity::{ExtensionIntegrity, IntegrityFault};
use crate::session::{GnomePlatform, GnomeSessionDriver, lock_client};
use std::sync::{Arc, Mutex};
use tessera_backend::DegradedReason;
use tessera_backend::operation::{Clock, SystemClock};
use tessera_backend::package::CompositorPackage;
use tessera_backend::registry::{
    BackendError, BackendFactory, BackendSlug, ExtensionIntegrityFault, Probe, SessionDriver,
    SessionFacts, UnavailableReason,
};
use tessera_backend_bridge::IpcFault;

/// The adapter factory for GNOME Wayland.
#[derive(Clone)]
pub struct GnomeWaylandAdapter {
    client: Arc<Mutex<GnomeIpcClient>>,
    integrity: Option<ExtensionIntegrity>,
    redial: Option<Arc<Redialer>>,
    clock: Arc<dyn Clock>,
}

impl Default for GnomeWaylandAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl GnomeWaylandAdapter {
    pub fn new() -> Self {
        Self::with_client(GnomeIpcClient::new())
    }

    pub fn with_client(client: GnomeIpcClient) -> Self {
        Self {
            client: Arc::new(Mutex::new(client)),
            integrity: None,
            redial: None,
            clock: Arc::new(SystemClock),
        }
    }

    /// Compares the installed extension with the shipped copy on every probe. An extension that
    /// differs and is connected keeps its operations, reported as degraded; without a connection
    /// the difference is the reason.
    pub fn with_integrity(mut self, integrity: ExtensionIntegrity) -> Self {
        self.integrity = Some(integrity);
        self
    }

    /// Compares the extension installed under `data_home` (`$XDG_DATA_HOME`) with the shipped
    /// copy, as [`Self::with_integrity`] does.
    pub fn with_data_home(self, data_home: &std::path::Path) -> Self {
        self.with_integrity(ExtensionIntegrity::new(
            crate::extension::installed_script(data_home),
            crate::integrity::SHIPPED_EXTENSION_JS,
        ))
    }

    /// Makes every driver this adapter opens redial a lost extension; see [`SessionDriver::tick`].
    pub fn with_redial(mut self, redial: Redialer) -> Self {
        self.redial = Some(Arc::new(redial));
        self
    }
    /// Injects the monotonic clock used by opened drivers for redial backoff and operation timestamps.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    pub fn client(&self) -> Arc<Mutex<GnomeIpcClient>> {
        Arc::clone(&self.client)
    }

    fn platform(&self) -> GnomePlatform {
        GnomePlatform::new(Arc::clone(&self.client))
            .with_redial(self.redial.clone())
            .with_clock(Arc::clone(&self.clock))
    }
}

/// The slug of the GNOME Shell Wayland adapter.
pub const GNOME_WAYLAND_SLUG: BackendSlug = BackendSlug::new("gnome_wayland");

impl BackendFactory for GnomeWaylandAdapter {
    fn id(&self) -> BackendSlug {
        GNOME_WAYLAND_SLUG
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["gnome", "mutter", "gnome_wayland"]
    }

    fn primary_identity_field(&self) -> tessera_core::IdentityField {
        tessera_core::IdentityField::AppId
    }

    fn package(&self) -> Option<&dyn CompositorPackage> {
        Some(&crate::contracts::GNOME_COMPOSITOR_PACKAGE)
    }

    fn serves(&self, session: &SessionFacts<'_>) -> bool {
        session.names_desktop("gnome")
            && session
                .session_type
                .is_some_and(|kind| kind.eq_ignore_ascii_case("wayland"))
    }

    fn probe(&self) -> Probe {
        let client = lock_client(&self.client);
        let connected = client.is_connected();
        let unverified = |detail: String| {
            Probe::unavailable(UnavailableReason::PeerUnverified {
                kind: tessera_backend::IntegrationKind::ShellExtension,
                detail,
            })
        };
        if !connected {
            match client.last_connect_failure() {
                Some(GnomeIpcError::Fault(fault @ IpcFault::IncompatibleVersion { .. })) => {
                    return Probe::unavailable(UnavailableReason::IntegrationIncompatible {
                        kind: tessera_backend::IntegrationKind::ShellExtension,
                        detail: fault.to_string(),
                    });
                }
                Some(
                    e @ (GnomeIpcError::UnauthorizedPeer { .. }
                    | GnomeIpcError::PeerCredentialsUnavailable(_)),
                ) => return unverified(e.to_string()),
                _ => {}
            }
            if let Some(detail) = client.last_refused_hello() {
                let detail = detail.to_owned();
                let refused_peer = [
                    crate::protocol::REASON_CONTROLLER_BUSY,
                    crate::protocol::REASON_FOREIGN_PEER,
                ]
                .contains(&detail.as_str());
                return Probe::unavailable(if refused_peer {
                    UnavailableReason::PeerRefused {
                        kind: tessera_backend::IntegrationKind::ShellExtension,
                        detail,
                    }
                } else {
                    UnavailableReason::IntegrationIncompatible {
                        kind: tessera_backend::IntegrationKind::ShellExtension,
                        detail,
                    }
                });
            }
        }
        let mut outdated = connected && client.older_protocol;
        if let Some(integrity) = &self.integrity {
            let path = integrity.installed().to_path_buf();
            let fault = |fault| Probe::unavailable(UnavailableReason::ExtensionIntegrity(fault));
            match integrity.check() {
                Ok(()) => {}
                // An extension of another release that speaks an accepted protocol keeps its
                // operations: an update of Tessera does not update it.
                Err(IntegrityFault::Drifted) if connected => outdated = true,
                Err(IntegrityFault::Drifted) => {
                    return fault(ExtensionIntegrityFault::Drifted { path });
                }
                Err(IntegrityFault::Unreadable(cause)) => {
                    return fault(ExtensionIntegrityFault::Unreadable { path, cause });
                }
                // Installed elsewhere (system dir) while connected: cannot compare; not absent.
                Err(IntegrityFault::Missing) if connected => {
                    return fault(ExtensionIntegrityFault::Missing { path });
                }
                Err(IntegrityFault::Missing) => {}
            }
        }
        let operations = client.announced_operations();
        if outdated {
            let reason = DegradedReason::IntegrationDrifted {
                kind: tessera_backend::IntegrationKind::ShellExtension,
            };
            Probe::available_degraded(operations, operations.iter().map(|op| (op, reason.clone())))
        } else if connected {
            Probe::available(operations)
        } else {
            Probe::unavailable(UnavailableReason::IntegrationAbsent {
                kind: tessera_backend::IntegrationKind::ShellExtension,
            })
        }
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        if let Some(reason) = probe.reason() {
            return Err(BackendError::UnavailableBackend {
                id: self.id(),
                reason: reason.clone(),
            });
        }
        Ok(Box::new(GnomeSessionDriver::new(self.platform())))
    }

    /// The dump must name the backend and its support tier even where the extension is
    /// not reachable, so the session opens regardless of the probe; the driver offers the
    /// inspection facet only while the extension announces `window_inspect`.
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(GnomeSessionDriver::new(self.platform())))
    }
}

#[cfg(test)]
mod poison_tests {
    use super::*;

    #[test]
    fn a_poisoned_client_is_discarded_and_reported_unavailable() {
        let adapter = GnomeWaylandAdapter::with_client(GnomeIpcClient::new());
        let shared = adapter.client();
        let _ = std::thread::spawn(move || {
            let _held = shared.lock().expect("fresh lock");
            panic!("interrupt the exchange");
        })
        .join();
        assert!(adapter.client().is_poisoned());

        let probe = adapter.probe();
        assert!(matches!(
            probe.reason(),
            Some(UnavailableReason::IntegrationAbsent {
                kind: tessera_backend::IntegrationKind::ShellExtension
            })
        ));
        assert!(
            !adapter.client().is_poisoned(),
            "recovery clears the poison"
        );
    }
}
