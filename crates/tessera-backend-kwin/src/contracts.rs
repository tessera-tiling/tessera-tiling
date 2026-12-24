// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-backend` contract implementations for KWin Wayland.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tessera_backend::endpoint::{CompositorEndpoint, EndpointError, EndpointNotice};
use tessera_backend::ipc_trust::{PeerAttestor, PeerRefusal};
use tessera_backend::operation::{SettleBudgets, SettlePolicy};
use tessera_backend::package::{
    CompositorPackage, PackageDescriptor, PackageError, PackageInstallOutcome,
    PackageRemoveOutcome, PackageStatus,
};

use crate::error::KWinIpcError;
use crate::integrity::{ScriptInstall, inspect_installed, installed_main_js};
use crate::origin::PeerOrigin;
use crate::package::{MAIN_SCRIPT, main_js, metadata_json};
use crate::protocol::SCRIPT_PLUGIN_ID;

/// Adapter bridging [`PeerOrigin`] to [`PeerAttestor`].
pub struct KwinPeerAttestor<O: PeerOrigin>(pub O);

impl<O: PeerOrigin> PeerAttestor<(&str, &str)> for KwinPeerAttestor<O> {
    fn attest(&self, peer: &(&str, &str)) -> Result<(), PeerRefusal> {
        let (sender, owner) = *peer;
        match self.0.authorize(sender, owner) {
            Ok(()) => Ok(()),
            Err(KWinIpcError::UnverifiableOrigin { peer }) => {
                Err(PeerRefusal::UnverifiableProcess(peer))
            }
            Err(other) => Err(PeerRefusal::CredentialsUnavailable(other.to_string())),
        }
    }
}

/// Pre-selection [`CompositorEndpoint`] lifecycle for the KWin D-Bus service.
#[derive(Clone, Copy, Debug, Default)]
pub struct KwinCompositorEndpoint;

impl CompositorEndpoint for KwinCompositorEndpoint {
    fn prepare_controller(
        &self,
        _grace: Duration,
        _on_notice: &(dyn Fn(EndpointNotice) + Send + Sync),
    ) -> Result<(), EndpointError> {
        Ok(())
    }
}

/// [`CompositorPackage`] implementation for the shipped KWin 6 script package.
#[derive(Clone, Copy, Debug, Default)]
pub struct KwinCompositorPackage;

impl CompositorPackage for KwinCompositorPackage {
    fn metadata(&self) -> PackageDescriptor {
        PackageDescriptor {
            title_id: "ui-integration-script-title",
            description_id: "ui-integration-script-description",
            group_title_id: "ui-section-integration",
        }
    }

    fn location(&self, data_home: &Path) -> PathBuf {
        data_home.join("kwin/scripts").join(SCRIPT_PLUGIN_ID)
    }

    fn inspect(&self, data_home: &Path) -> PackageStatus {
        let main = installed_main_js(data_home);
        match inspect_installed(&main, main_js()) {
            ScriptInstall::Matches => PackageStatus::Installed,
            ScriptInstall::Missing => PackageStatus::Absent,
            ScriptInstall::Drifted { .. } => PackageStatus::Outdated,
            ScriptInstall::Unreadable { detail } => PackageStatus::Unreadable(detail),
        }
    }

    fn install(&self, data_home: &Path) -> Result<PackageInstallOutcome, PackageError> {
        let root = self.location(data_home);
        let code_dir = root.join("contents").join(
            Path::new(MAIN_SCRIPT)
                .parent()
                .unwrap_or_else(|| Path::new("code")),
        );
        std::fs::create_dir_all(&code_dir).map_err(|e| PackageError::Files(e.to_string()))?;
        std::fs::write(root.join("metadata.json"), metadata_json())
            .map_err(|e| PackageError::Files(e.to_string()))?;
        std::fs::write(installed_main_js(data_home), main_js())
            .map_err(|e| PackageError::Files(e.to_string()))?;
        Ok(PackageInstallOutcome {
            enable_failure: None,
        })
    }

    fn remove(&self, data_home: &Path) -> Result<PackageRemoveOutcome, PackageError> {
        crate::install::remove_files(data_home).map_err(|e| PackageError::Files(e.to_string()))?;
        Ok(PackageRemoveOutcome {
            cleanup_failures: Vec::new(),
        })
    }
}

/// Settle timing policy for KWin Wayland.
#[derive(Clone, Copy, Debug, Default)]
pub struct KwinSettlePolicy;

impl SettlePolicy for KwinSettlePolicy {
    fn settle_budgets(&self) -> SettleBudgets {
        SettleBudgets::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::KWinWaylandAdapter;
    use crate::origin::UnverifiableOrigin;
    use tessera_backend::registry::{BackendFactory, SupportTier};

    #[test]
    fn kwin_adapter_declares_metadata_and_settle_policy() {
        let adapter = KWinWaylandAdapter::new();
        assert!(adapter.aliases().contains(&"kwin"));
        assert!(adapter.aliases().contains(&"kde"));
        assert_eq!(adapter.support_tier(), SupportTier::Verified);
        assert_eq!(
            adapter.primary_identity_field(),
            tessera_core::IdentityField::AppId
        );
        assert!(adapter.package().is_some());
        assert_eq!(KwinSettlePolicy.settle_budgets(), SettleBudgets::DEFAULT);
    }

    #[test]
    fn kwin_package_preserves_files_behind_a_linked_package() {
        let home = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = KwinCompositorPackage.location(home.path());
        std::fs::create_dir_all(root.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(outside.path(), &root).unwrap();
        let metadata = outside.path().join("metadata.json");
        std::fs::write(&metadata, b"original").unwrap();

        let result = KwinCompositorPackage.install(home.path());
        assert_eq!(std::fs::read(metadata).unwrap(), b"original");
        assert!(!outside.path().join("contents").exists());
        assert_eq!(
            result,
            Err(PackageError::Files(format!(
                "{} is a symbolic link",
                root.display()
            )))
        );
    }

    #[test]
    fn kwin_package_installs_inspects_and_removes() {
        let temp = tempfile::tempdir().expect("tempdir");
        let pkg = KwinCompositorPackage;
        assert_eq!(pkg.inspect(temp.path()), PackageStatus::Absent);
        pkg.install(temp.path()).expect("install");
        assert_eq!(pkg.inspect(temp.path()), PackageStatus::Installed);
        pkg.remove(temp.path()).expect("remove");
        assert_eq!(pkg.inspect(temp.path()), PackageStatus::Absent);
    }

    #[test]
    fn kwin_peer_attestor_and_endpoint_fail_closed_cleanly() {
        let attestor = KwinPeerAttestor(UnverifiableOrigin);
        assert!(matches!(
            attestor.attest(&(":1.10", ":1.20")),
            Err(PeerRefusal::UnverifiableProcess(_))
        ));
        KwinCompositorEndpoint
            .prepare_controller(Duration::from_millis(10), &|_| {})
            .expect("prepare");
        KwinCompositorEndpoint
            .prepare_inspection()
            .expect("inspect");
    }
}
