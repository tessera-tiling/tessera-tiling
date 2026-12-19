// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-backend` contract implementations for GNOME Shell Wayland.

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tessera_backend::endpoint::{CompositorEndpoint, EndpointError, EndpointNotice};
use tessera_backend::ipc_trust::{PeerAttestor, PeerRefusal};
use tessera_backend::package::{
    CompositorPackage, PackageDescriptor, PackageError, PackageInstallOutcome,
    PackageRemoveOutcome, PackageStatus,
};

use crate::error::GnomeIpcError;
use crate::integrity::{
    ExtensionIntegrity, IntegrityFault, SHIPPED_EXTENSION_FILES, SHIPPED_EXTENSION_JS,
};
use crate::transport::{DefaultPeerVerifier, PeerVerifier};

impl PeerAttestor<UnixStream> for DefaultPeerVerifier {
    fn attest(&self, peer: &UnixStream) -> Result<(), PeerRefusal> {
        let expected_uid = rustix::process::getuid().as_raw();
        match self.verify(peer, expected_uid) {
            Ok(_) => Ok(()),
            Err(GnomeIpcError::UnauthorizedPeer {
                peer_uid,
                expected_uid,
            }) => Err(PeerRefusal::ForeignUid {
                peer_uid,
                expected_uid,
            }),
            Err(GnomeIpcError::PeerCredentialsUnavailable(detail)) => {
                Err(PeerRefusal::CredentialsUnavailable(detail))
            }
            Err(other) => Err(PeerRefusal::UnverifiableProcess(other.to_string())),
        }
    }
}

/// Pre-selection [`CompositorEndpoint`] lifecycle for the GNOME Shell IPC socket.
#[derive(Clone, Debug, Default)]
pub struct GnomeCompositorEndpoint {
    socket_path: Option<PathBuf>,
}

impl GnomeCompositorEndpoint {
    /// Creates an endpoint targeting `socket_path` (or the default user runtime socket when `None`).
    #[must_use]
    pub const fn new(socket_path: Option<PathBuf>) -> Self {
        Self { socket_path }
    }
}

impl CompositorEndpoint for GnomeCompositorEndpoint {
    fn prepare_controller(
        &self,
        _grace: Duration,
        _on_notice: &(dyn Fn(EndpointNotice) + Send + Sync),
    ) -> Result<(), EndpointError> {
        let _ = &self.socket_path;
        Ok(())
    }
}

/// [`CompositorPackage`] implementation for the shipped GNOME Shell extension.
#[derive(Clone, Copy, Debug, Default)]
pub struct GnomeCompositorPackage;

/// Shared static [`GnomeCompositorPackage`] instance returned by [`BackendFactory::package`].
pub static GNOME_COMPOSITOR_PACKAGE: GnomeCompositorPackage = GnomeCompositorPackage;

impl CompositorPackage for GnomeCompositorPackage {
    fn metadata(&self) -> PackageDescriptor {
        PackageDescriptor {
            title_id: "ui-integration-gnome-title",
            description_id: "ui-integration-gnome-description",
            group_title_id: "ui-integration-group-title",
        }
    }

    fn location(&self, data_home: &Path) -> PathBuf {
        crate::extension::extension_dir(data_home)
    }

    fn inspect(&self, data_home: &Path) -> PackageStatus {
        let dir = self.location(data_home);
        if !dir.exists() {
            return PackageStatus::Absent;
        }
        match ExtensionIntegrity::new(dir.join("extension.js"), SHIPPED_EXTENSION_JS).check() {
            Ok(()) => PackageStatus::Installed,
            Err(IntegrityFault::Missing) => PackageStatus::Absent,
            Err(IntegrityFault::Drifted) => PackageStatus::Outdated,
            Err(IntegrityFault::Unreadable(detail)) => PackageStatus::Unreadable(detail),
        }
    }

    fn install(&self, data_home: &Path) -> Result<PackageInstallOutcome, PackageError> {
        let dir = self.location(data_home);
        std::fs::create_dir_all(&dir).map_err(|e| PackageError::Files(e.to_string()))?;
        for file in SHIPPED_EXTENSION_FILES {
            std::fs::write(dir.join(file.name), file.bytes)
                .map_err(|e| PackageError::Files(e.to_string()))?;
        }
        Ok(PackageInstallOutcome {
            enable_failure: None,
        })
    }

    fn remove(&self, data_home: &Path) -> Result<PackageRemoveOutcome, PackageError> {
        let dir = self.location(data_home);
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(|e| PackageError::Files(e.to_string()))?;
        }
        Ok(PackageRemoveOutcome {
            cleanup_failures: Vec::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GnomeWaylandAdapter;
    use tessera_backend::operation::DiagnosticCode;
    use tessera_backend::registry::{BackendFactory, SupportTier};

    #[test]
    fn gnome_adapter_declares_metadata() {
        let adapter = GnomeWaylandAdapter::new();
        assert!(adapter.aliases().contains(&"gnome"));
        assert!(adapter.aliases().contains(&"mutter"));
        assert_eq!(adapter.support_tier(), SupportTier::Verified);
        assert_eq!(
            adapter.primary_identity_field(),
            tessera_core::IdentityField::AppId
        );
        assert!(adapter.package().is_some());
    }

    #[test]
    fn gnome_package_installs_inspects_and_removes() {
        let temp = tempfile::tempdir().expect("tempdir");
        let pkg = GnomeCompositorPackage;
        assert_eq!(pkg.inspect(temp.path()), PackageStatus::Absent);
        pkg.install(temp.path()).expect("install");
        assert_eq!(pkg.inspect(temp.path()), PackageStatus::Installed);
        pkg.remove(temp.path()).expect("remove");
        assert_eq!(pkg.inspect(temp.path()), PackageStatus::Absent);
    }

    #[test]
    fn gnome_package_location_is_the_shipped_metadata_uuid() {
        let metadata: serde_json::Value =
            serde_json::from_slice(crate::integrity::SHIPPED_METADATA).expect("metadata.json");
        let uuid = metadata["uuid"].as_str().expect("uuid");
        let location = GnomeCompositorPackage.location(Path::new("/data"));
        assert_eq!(location.file_name().and_then(|n| n.to_str()), Some(uuid));
    }

    #[test]
    fn gnome_endpoint_prepares_cleanly() {
        let endpoint = GnomeCompositorEndpoint::new(None);
        endpoint
            .prepare_controller(Duration::from_millis(10), &|_| {})
            .expect("prepare");
        endpoint.prepare_inspection().expect("inspect");
        let _ = DiagnosticCode::CapabilityUnavailable;
    }
}
