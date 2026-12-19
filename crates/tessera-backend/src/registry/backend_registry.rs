// SPDX-License-Identifier: GPL-3.0-or-later
//! The backend registry: the compiled-in factories, the selection among them and the one place
//! a factory opens a session.

use std::fmt;
use std::sync::Arc;

use super::{
    BackendError, BackendFactory, BackendSession, BackendSlug, NativeSessionFacts, PermissionGate,
    PermissionStatus, Probe, SessionFacts, UnavailableReason, validate_required_operations,
};
use crate::capabilities::{BackendOperation, OperationSet};
use crate::operation::{Clock, SystemClock};

/// How [`open_session`] builds the driver of a session.
enum OpenMode {
    /// The adapter's operating session.
    Operating,
    /// The adapter's read-only inspection session, with whatever `probe` declares.
    Inspection,
    /// A session that observes nothing: the adapter's inspection session only redials
    /// the integration, and the `probe` is not its capability source.
    Unreachable {
        reselect_after: std::time::Duration,
        clock: Arc<dyn Clock>,
    },
}

/// The one place a factory opens a driver and wraps it in a [`BackendSession`].
fn open_session(
    factory: &dyn BackendFactory,
    probe: &Probe,
    mode: OpenMode,
    own_pid: Option<u32>,
) -> Result<BackendSession, BackendError> {
    let id = factory.id();
    let session = match mode {
        OpenMode::Operating => BackendSession::new(id, probe, factory.open(probe)?),
        OpenMode::Inspection => BackendSession::new(id, probe, factory.open_inspection()?),
        OpenMode::Unreachable {
            reselect_after,
            clock,
        } => BackendSession::unreachable(id, factory.open_inspection().ok(), reselect_after, clock),
    };
    let session = session.with_own_pid(own_pid);
    let session = session.with_metadata(factory.support_tier(), factory.primary_identity_field());
    let (permission_status, withholds_window_mutations, system_settings_uri) =
        match factory.permission_gate() {
            Some(gate) => (
                gate.status(),
                gate.withholds_window_mutations(),
                gate.system_settings_uri(),
            ),
            None => {
                let status = factory.permission_status();
                (status, status == PermissionStatus::Missing, None)
            }
        };
    Ok(session.with_permission(
        permission_status,
        withholds_window_mutations,
        system_settings_uri,
    ))
}

/// Compiled-in factories, in selection preference order.
#[derive(Clone, Default)]
pub struct BackendRegistry {
    factories: Vec<&'static dyn BackendFactory>,
    own_pid: Option<u32>,
}

impl BackendRegistry {
    pub const fn new() -> Self {
        Self {
            factories: Vec::new(),
            own_pid: None,
        }
    }
    /// Sets the PID of the application process so adapters can recognize its windows.
    pub fn with_own_pid(mut self, own_pid: u32) -> Self {
        self.own_pid = Some(own_pid);
        self
    }

    /// Adds one compiled-in factory.
    ///
    /// Configuring a backend at runtime is impossible: the set is fixed at
    /// build time by the composition root.
    pub fn register(mut self, factory: &'static dyn BackendFactory) -> Self {
        if !self
            .factories
            .iter()
            .any(|known| known.id() == factory.id())
        {
            self.factories.push(factory);
        }
        self
    }

    /// Backends compiled into this build, in preference order.
    pub fn ids(&self) -> Vec<BackendSlug> {
        self.factories.iter().map(|factory| factory.id()).collect()
    }

    /// Resolves a configured backend name or alias against the registered factories.
    #[must_use]
    pub fn resolve_slug(&self, name: &str) -> Option<BackendSlug> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        self.factories.iter().find_map(|factory| {
            let id = factory.id();
            if id.as_str().eq_ignore_ascii_case(trimmed)
                || factory
                    .aliases()
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(trimmed))
            {
                Some(id)
            } else {
                None
            }
        })
    }

    /// Installable compositor package for the first matching factory that declares one.
    pub fn package_for(
        &self,
        facts: &SessionFacts<'_>,
    ) -> Option<&dyn crate::package::CompositorPackage> {
        self.factories
            .iter()
            .filter(|factory| factory.serves(facts))
            .find_map(|factory| factory.package())
    }
    /// Reads the current permission state of the factory identified by `backend`.
    ///
    /// No result is cached: permissions can change while the process is running.
    pub fn permission_status_for(&self, backend: BackendSlug) -> PermissionStatus {
        self.factories
            .iter()
            .find(|factory| factory.id() == backend)
            .map_or(PermissionStatus::NotRequired, |factory| {
                factory
                    .permission_gate()
                    .map_or_else(|| factory.permission_status(), PermissionGate::status)
            })
    }

    /// Live permission gate of `backend`, when it declares one.
    pub fn permission_gate_for(&self, backend: BackendSlug) -> Option<&dyn PermissionGate> {
        self.factories
            .iter()
            .find(|factory| factory.id() == backend)
            .and_then(|factory| factory.permission_gate())
    }
    /// The live permission state of the first factory in selection order.
    ///
    /// The registry is expected to contain the factories that can serve the current session.
    /// No result is cached: permissions can change while the process is running.
    pub fn permission_status(&self) -> PermissionStatus {
        self.factories
            .first()
            .map_or(PermissionStatus::NotRequired, |factory| {
                factory.permission_status()
            })
    }

    /// Filters this registry down to the factories that declare they can serve
    /// the given session.
    pub fn for_session(&self, session: &SessionFacts<'_>) -> Self {
        Self {
            own_pid: self.own_pid,
            factories: self
                .factories
                .iter()
                .copied()
                .filter(|factory| factory.serves(session))
                .collect(),
        }
    }

    /// Prepares the pre-selection controller endpoint for every matching factory that declares one.
    pub fn serve_matching(
        &self,
        facts: &SessionFacts<'_>,
        grace: std::time::Duration,
        on_notice: &(dyn Fn(crate::endpoint::EndpointNotice) + Send + Sync),
    ) -> Result<(), crate::endpoint::EndpointError> {
        for factory in &self.factories {
            if factory.serves(facts)
                && let Some(endpoint) = factory.endpoint()
            {
                endpoint.prepare_controller(grace, on_notice)?;
            }
        }
        Ok(())
    }

    /// Connects read-only inspection endpoints for every matching factory that declares one.
    pub fn connect_readonly_matching(
        &self,
        facts: &SessionFacts<'_>,
    ) -> Result<(), crate::endpoint::EndpointError> {
        for factory in &self.factories {
            if factory.serves(facts)
                && let Some(endpoint) = factory.endpoint()
            {
                endpoint.prepare_inspection()?;
            }
        }
        Ok(())
    }
    /// Native operating-system session facts from first registered backend that reports them.
    pub fn native_session_facts(&self) -> Option<NativeSessionFacts> {
        self.factories
            .iter()
            .find_map(|factory| factory.native_session_facts())
    }

    /// Opens a read-only inspection session for the diagnostic dumps.
    ///
    /// This path opens inspection without requiring a window manager, then
    /// probes adapter capabilities separately. The first adapter that can
    /// inspect wins; a backend that cannot inspect reports the reason.
    pub fn select_inspection(&self) -> Result<BackendSession, BackendError> {
        let mut reasons = Vec::new();
        for factory in &self.factories {
            let adapter_probe = factory.probe_inspection();
            let operations = if adapter_probe.is_available() {
                adapter_probe
                    .operations()
                    .with(BackendOperation::WindowInspect)
            } else {
                OperationSet::from_slice(&[BackendOperation::WindowInspect])
            };
            let probe = Probe::available_degraded(
                operations,
                adapter_probe.degraded_operations().iter().cloned(),
            )
            .with_unavailable_reasons(adapter_probe.unavailable_reasons().iter().cloned())
            .with_conditions(adapter_probe.conditions().iter().copied());
            match open_session(*factory, &probe, OpenMode::Inspection, self.own_pid) {
                Ok(session) => return Ok(session),
                Err(error) => reasons.push((
                    factory.id(),
                    UnavailableReason::InspectionSessionFailed {
                        detail: error.to_string(),
                    },
                )),
            }
        }
        Err(BackendError::NoAvailableBackend { reasons })
    }

    /// Selects and opens one session.
    ///
    /// `requested` narrows selection to one backend; an unavailable or unknown
    /// request fails instead of silently falling back to another backend.
    pub fn select(&self, requested: Option<BackendSlug>) -> Result<BackendSession, BackendError> {
        self.select_with(requested, true)
    }

    /// Selects one session even when it cannot support tiling.
    ///
    /// A provider may open below the tiling minimum (plan §3.2), in diagnostic
    /// mode with tiling off. An adapter that meets the minimum is still
    /// preferred, and an unavailable one is still refused.
    pub fn select_diagnostic(&self) -> Result<BackendSession, BackendError> {
        self.select_with(None, false)
    }

    /// Opens the session of a backend whose installable component (for example a shell
    /// extension) is absent, incompatible or unverified: it observes nothing, claims no
    /// operation and never tiles. Only the preferences window uses it, so the reader can
    /// install the component; the daemon keeps [`select`](Self::select)'s refusal.
    ///
    /// Any other unavailable reason stays an error: nothing the reader installs would fix it.
    pub fn select_unreachable(&self) -> Result<BackendSession, BackendError> {
        self.select_unreachable_with(tessera_core::ops::RESELECT_AFTER, Arc::new(SystemClock))
    }

    /// [`select_unreachable`](Self::select_unreachable) with the interval at which a connected
    /// observer asks again for a selection that was refused, read from `clock`; tests inject a
    /// short or a long interval and move a fake clock by hand instead of sleeping.
    #[doc(hidden)]
    pub fn select_unreachable_with(
        &self,
        reselect_after: std::time::Duration,
        clock: Arc<dyn Clock>,
    ) -> Result<BackendSession, BackendError> {
        self.select_unreachable_where(
            reselect_after,
            clock,
            UnavailableReason::awaits_installable_component,
        )
    }

    /// Opens the session of a backend whose compositor script has not connected, for the
    /// daemon: it observes nothing and never tiles, and asks again for a selection once the
    /// script is seen, so the daemon keeps running and reconnects instead of exiting.
    pub fn select_awaiting_connection(&self) -> Result<BackendSession, BackendError> {
        self.select_awaiting_connection_with(
            tessera_core::ops::RESELECT_AFTER,
            Arc::new(SystemClock),
        )
    }

    /// [`select_awaiting_connection`](Self::select_awaiting_connection) with an injected interval
    /// and clock, as [`select_unreachable_with`](Self::select_unreachable_with).
    #[doc(hidden)]
    pub fn select_awaiting_connection_with(
        &self,
        reselect_after: std::time::Duration,
        clock: Arc<dyn Clock>,
    ) -> Result<BackendSession, BackendError> {
        self.select_unreachable_where(reselect_after, clock, UnavailableReason::awaits_connection)
    }

    fn select_unreachable_where(
        &self,
        reselect_after: std::time::Duration,
        clock: Arc<dyn Clock>,
        wanted: fn(&UnavailableReason) -> bool,
    ) -> Result<BackendSession, BackendError> {
        let mut reasons = Vec::new();
        for factory in &self.factories {
            let probe = factory.probe();
            match probe.reason() {
                Some(reason) if wanted(reason) => {
                    return open_session(
                        *factory,
                        &probe,
                        OpenMode::Unreachable {
                            reselect_after,
                            clock,
                        },
                        self.own_pid,
                    );
                }
                Some(reason) => reasons.push((factory.id(), reason.clone())),
                None => {}
            }
        }
        Err(BackendError::NoAvailableBackend { reasons })
    }

    fn select_with(
        &self,
        requested: Option<BackendSlug>,
        require_tiling: bool,
    ) -> Result<BackendSession, BackendError> {
        if let Some(id) = requested {
            let factory = self
                .factories
                .iter()
                .find(|factory| factory.id() == id)
                .ok_or(BackendError::UnsupportedBackend { id })?;
            let probe = factory.probe();
            if let Some(reason) = probe.reason() {
                return Err(BackendError::UnavailableBackend {
                    id,
                    reason: reason.clone(),
                });
            }
            validate_required_operations(id, probe.operations())?;
            return open_session(*factory, &probe, OpenMode::Operating, self.own_pid);
        }

        let mut reasons = Vec::new();
        let mut below_minimum: Option<(&dyn BackendFactory, Probe)> = None;
        let single = self.factories.len() == 1;
        for factory in &self.factories {
            let id = factory.id();
            let probe = factory.probe();
            if let Some(reason) = probe.reason() {
                // With a single candidate there is nothing to compare against, so
                // surface the precise error instead of an aggregate.
                if single {
                    return Err(BackendError::UnavailableBackend {
                        id,
                        reason: reason.clone(),
                    });
                }
                reasons.push((id, reason.clone()));
                continue;
            }
            if let Some(operation) = probe.operations().missing_tiling_requirements().first() {
                if single && require_tiling {
                    validate_required_operations(id, probe.operations())?;
                }
                if require_tiling {
                    reasons.push((
                        id,
                        UnavailableReason::MissingRequiredOperation {
                            operation: *operation,
                        },
                    ));
                    continue;
                }
                below_minimum.get_or_insert((*factory, probe));
                continue;
            }
            return open_session(*factory, &probe, OpenMode::Operating, self.own_pid);
        }
        if let Some((factory, probe)) = below_minimum {
            return open_session(factory, &probe, OpenMode::Operating, self.own_pid);
        }

        Err(BackendError::NoAvailableBackend { reasons })
    }
}

impl fmt::Debug for BackendRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackendRegistry")
            .field("backends", &self.ids())
            .finish()
    }
}
