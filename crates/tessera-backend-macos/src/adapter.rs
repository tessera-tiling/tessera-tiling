// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS Accessibility backend factory and capability construction.

use std::sync::Arc;

use tessera_backend::Facet;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::registry::{
    BackendError, BackendFactory, BackendSlug, DegradedReason, NativeSessionFacts, PermissionGate,
    PermissionStatus, Probe, SessionDriver, SessionFacts, UnsupportedReason,
};

use crate::client::AxClient;
use crate::session::MacOsAxSession;

/// What the client reports about the host, named so a call site cannot swap two flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacOsFeatures {
    /// Accessibility (TCC) permission is granted.
    pub trusted: bool,
    /// A display-reconfiguration producer is running.
    pub observes: bool,
    /// A Carbon hotkey registrar exists.
    pub hotkeys: bool,
    /// The client can run a pick by click.
    pub pick: bool,
    /// The client can read the pointer position.
    pub pointer: bool,
}

/// The operations the missing Accessibility permission degrades; none once trusted.
/// `WindowInspect` stays offered (the facet exists) but errors with `PermissionRequired`
/// untrusted, so the report says so.
fn degradation(trusted: bool) -> Vec<(BackendOperation, DegradedReason)> {
    if trusted {
        Vec::new()
    } else {
        [
            BackendOperation::WindowMove,
            BackendOperation::WindowInspect,
        ]
        .map(|operation| (operation, DegradedReason::InputControlPermissionMissing))
        .to_vec()
    }
}

/// Why the operations this adapter never offers, or offers only while trusted, are unavailable.
/// An operation not named here reads as not implemented.
fn unavailable_reasons(trusted: bool) -> Vec<(BackendOperation, UnsupportedReason)> {
    let mut reasons = vec![
        (
            BackendOperation::WindowMaximize,
            UnsupportedReason::NoPublicMaximizeApi,
        ),
        (
            BackendOperation::WindowUnmaximize,
            UnsupportedReason::NoPublicMaximizeApi,
        ),
    ];
    reasons.extend(
        [
            BackendOperation::WorkspaceEnumerate,
            BackendOperation::WorkspaceObserve,
            BackendOperation::WorkspaceActivate,
            BackendOperation::WindowWorkspaceMove,
        ]
        .map(|operation| (operation, UnsupportedReason::NoPublicWorkspaceApi)),
    );
    if !trusted {
        reasons.extend(
            [
                BackendOperation::WindowMove,
                BackendOperation::WindowResize,
                BackendOperation::WindowFocusRequest,
                BackendOperation::WindowMinimize,
                BackendOperation::WindowFullscreen,
                BackendOperation::WindowPick,
                BackendOperation::OutputObserve,
            ]
            .map(|operation| (operation, UnsupportedReason::PermissionRequired)),
        );
    }
    reasons
}

/// Builds the [`OperationSet`] that the probe advertises based on TCC trust.
///
/// `hotkeys` (a Carbon registrar exists) is independent of trust: `RegisterEventHotKey`
/// needs no TCC grant. `pick` (the client can run a pick by click) is advertised only while
/// trusted: the hit-test under the click is an Accessibility call. `pointer` (the client can
/// read the pointer position) is independent of trust: the location needs no grant.
#[must_use]
pub fn macos_supported_operations(features: MacOsFeatures) -> OperationSet {
    let MacOsFeatures {
        trusted,
        observes,
        hotkeys,
        pick,
        pointer,
    } = features;
    let mut facets = vec![
        Facet::WindowFocusRead,
        Facet::OutputEnumeration,
        Facet::OutputGeometry,
        Facet::Inspection,
    ];
    if pointer {
        facets.push(Facet::PointerPosition);
    }
    if hotkeys {
        facets.extend([Facet::HotkeyRegister, Facet::HotkeyUnregister]);
    }
    if trusted {
        facets.extend([
            Facet::GeometryRequest,
            Facet::WindowFocusRequest,
            Facet::WindowMinimize,
            Facet::WindowFullscreen,
        ]);
        if pick {
            facets.push(Facet::Picker);
        }
    }
    let ops = OperationSet::serving(&facets);
    if observes {
        ops.with(BackendOperation::OutputObserve)
    } else {
        ops
    }
}

/// Live macOS Accessibility (TCC) permission gate.
pub struct MacOsPermissionGate<C: AxClient> {
    client: Arc<C>,
}

impl<C: AxClient> PermissionGate for MacOsPermissionGate<C> {
    fn status(&self) -> PermissionStatus {
        if self.client.is_process_trusted() {
            PermissionStatus::Granted
        } else {
            PermissionStatus::Missing
        }
    }

    fn withholds_window_mutations(&self) -> bool {
        !self.client.is_process_trusted()
    }

    fn system_settings_uri(&self) -> Option<&'static str> {
        Some("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
    }
}

/// Backend factory producing [`MacOsAxSession`] drivers.
pub struct MacOsAxFactory<C: AxClient + 'static> {
    client: Arc<C>,
    permission_gate: MacOsPermissionGate<C>,
}

impl<C: AxClient + 'static> MacOsAxFactory<C> {
    /// Creates a factory wrapping the given Accessibility client.
    pub fn new(client: Arc<C>) -> Self {
        let permission_gate = MacOsPermissionGate {
            client: Arc::clone(&client),
        };
        Self {
            client,
            permission_gate,
        }
    }

    /// Client handle used by this factory.
    #[must_use]
    pub fn client(&self) -> &Arc<C> {
        &self.client
    }
}

/// The slug of the macOS Accessibility adapter.
pub const MACOS_SLUG: BackendSlug = BackendSlug::new("macos");

impl<C: AxClient + 'static> BackendFactory for MacOsAxFactory<C> {
    fn id(&self) -> BackendSlug {
        MACOS_SLUG
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["ax", "accessibility", "aqua"]
    }

    fn support_tier(&self) -> tessera_backend::SupportTier {
        tessera_backend::SupportTier::Verified
    }

    fn primary_identity_field(&self) -> tessera_core::IdentityField {
        tessera_core::IdentityField::BundleId
    }

    fn probe(&self) -> Probe {
        let trusted = self.client.is_process_trusted();
        let features = MacOsFeatures {
            trusted,
            observes: trusted && self.client.supports_observation(),
            hotkeys: self.client.supports_hotkeys(),
            pick: self.client.supports_pick(),
            pointer: self.client.supports_pointer(),
        };
        let ops = macos_supported_operations(features);
        let degraded = degradation(trusted);
        let probe = if degraded.is_empty() {
            Probe::available(ops)
        } else {
            Probe::available_degraded(ops, degraded)
        };
        probe.with_unavailable_reasons(unavailable_reasons(trusted))
    }
    fn permission_status(&self) -> PermissionStatus {
        self.permission_gate.status()
    }

    fn permission_gate(&self) -> Option<&dyn PermissionGate> {
        Some(&self.permission_gate)
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(MacOsAxSession::new(self.client.clone())))
    }

    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(MacOsAxSession::new(self.client.clone())))
    }

    fn native_session_facts(&self) -> Option<NativeSessionFacts> {
        #[cfg(target_os = "macos")]
        {
            let info = objc2_foundation::NSProcessInfo::processInfo();
            let version = info.operatingSystemVersion();
            let build = info
                .operatingSystemVersionString()
                .to_string()
                .split_once("(Build ")
                .and_then(|(_, rest)| rest.split_once(')'))
                .map(|(build, _)| build)
                .filter(|build| !build.is_empty())
                .map(str::to_owned);
            Some(NativeSessionFacts::MacosAqua {
                major: u32::try_from(version.majorVersion).ok()?,
                minor: u32::try_from(version.minorVersion).ok()?,
                patch: u32::try_from(version.patchVersion).ok()?,
                build,
            })
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }

    fn serves(&self, session: &SessionFacts<'_>) -> bool {
        // A session with no desktop on a macOS build is the Aqua session; `DISPLAY` is ignored.
        session.is_macos() || (session.desktop.is_none() && cfg!(target_os = "macos"))
    }
}
