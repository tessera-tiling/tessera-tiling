// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS Accessibility backend factory and capability construction.

use std::sync::Arc;

use tessera_backend::registry::{
    BackendError, BackendFactory, BackendSlug, MACOS_PRIMARY_IDENTITY, MacOsFeatures,
    NativeSessionFacts, PermissionGate, PermissionStatus, Probe, SessionDriver, SessionFacts,
    macos_probe,
};

use crate::client::AxClient;
use crate::session::MacOsAxSession;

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
        MACOS_PRIMARY_IDENTITY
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
        macos_probe(features)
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
        session.serves_aqua(cfg!(target_os = "macos"))
    }
}
