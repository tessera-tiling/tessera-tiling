// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tessera_backend::facets::{ApplicationName, ScreenSpace, executable_name};
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendRegistry, BackendSlug, CompositorEndpoint,
    CompositorPackage, EndpointError, EndpointNotice, OperationSet, PackageDescriptor,
    PackageError, PackageInstallOutcome, PackageRemoveOutcome, PackageStatus, PeerAttestor,
    PeerRefusal, Probe, SessionDriver, SessionFacts, SettleBudgets, SettlePolicy, Snapshot,
    SupportTier,
};
use tessera_core::IdentityField;

struct FakeDriver;

impl SessionDriver for FakeDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::NoInventory)
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }

    fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        Some(self)
    }
}
impl ApplicationName for FakeDriver {
    fn application_name(&self, _pid: Option<u32>, _app_id: &str) -> Option<String> {
        None
    }

    fn executable_name(&self, pid: u32) -> Option<String> {
        (pid == 42).then(|| "kitty".to_owned())
    }
}

/// A session whose adapter provides no naming capability at all.
struct NoNamingDriver;

impl SessionDriver for NoNamingDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::NoInventory)
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }
}

struct NoNamingFactory;

impl BackendFactory for NoNamingFactory {
    fn id(&self) -> BackendSlug {
        BackendSlug::new("no_naming")
    }

    fn probe(&self) -> Probe {
        Probe::available(OperationSet::from_slice(&tessera_backend::TILING_REQUIRED))
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(NoNamingDriver))
    }
}

struct FakeEndpoint {
    controller_called: AtomicBool,
    inspection_called: AtomicBool,
}

impl CompositorEndpoint for FakeEndpoint {
    fn prepare_controller(
        &self,
        _grace: Duration,
        on_notice: &(dyn Fn(EndpointNotice) + Send + Sync),
    ) -> Result<(), EndpointError> {
        self.controller_called.store(true, Ordering::SeqCst);
        on_notice(EndpointNotice::OriginUnreadable {
            detail: "test".to_owned(),
        });
        Ok(())
    }

    fn prepare_inspection(&self) -> Result<(), EndpointError> {
        self.inspection_called.store(true, Ordering::SeqCst);
        Ok(())
    }
}

struct FakePackage;

impl CompositorPackage for FakePackage {
    fn metadata(&self) -> PackageDescriptor {
        PackageDescriptor {
            title_id: "title",
            description_id: "desc",
            group_title_id: "group",
        }
    }

    fn location(&self, data_home: &Path) -> PathBuf {
        data_home.join("fake")
    }

    fn inspect(&self, _data_home: &Path) -> PackageStatus {
        PackageStatus::Connected
    }

    fn install(&self, _data_home: &Path) -> Result<PackageInstallOutcome, PackageError> {
        Ok(PackageInstallOutcome {
            enable_failure: None,
        })
    }

    fn remove(&self, _data_home: &Path) -> Result<PackageRemoveOutcome, PackageError> {
        Ok(PackageRemoveOutcome {
            cleanup_failures: Vec::new(),
        })
    }
}

struct FakeFactory {
    endpoint: FakeEndpoint,
    package: FakePackage,
}

impl BackendFactory for FakeFactory {
    fn id(&self) -> BackendSlug {
        BackendSlug::new("fake_wayland")
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["fake-wayland"]
    }

    fn support_tier(&self) -> SupportTier {
        SupportTier::Experimental
    }

    fn primary_identity_field(&self) -> IdentityField {
        IdentityField::AppId
    }

    fn endpoint(&self) -> Option<&dyn CompositorEndpoint> {
        Some(&self.endpoint)
    }

    fn package(&self) -> Option<&dyn CompositorPackage> {
        Some(&self.package)
    }

    fn probe(&self) -> Probe {
        Probe::available(OperationSet::from_slice(&tessera_backend::TILING_REQUIRED))
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(FakeDriver))
    }
}

struct UidAttestor(u32);

impl PeerAttestor<u32> for UidAttestor {
    fn attest(&self, peer: &u32) -> Result<(), PeerRefusal> {
        if *peer == self.0 {
            Ok(())
        } else {
            Err(PeerRefusal::ForeignUid {
                peer_uid: *peer,
                expected_uid: self.0,
            })
        }
    }
}

struct DefaultSettle;
impl SettlePolicy for DefaultSettle {}

#[test]
fn factory_metadata_endpoints_packages_attestor_and_settle_policy_work() {
    static FACTORY: FakeFactory = FakeFactory {
        endpoint: FakeEndpoint {
            controller_called: AtomicBool::new(false),
            inspection_called: AtomicBool::new(false),
        },
        package: FakePackage,
    };

    let registry = BackendRegistry::new().register(&FACTORY);
    let facts = SessionFacts::default().with_session_type(Some("wayland"));
    let noticed = AtomicBool::new(false);
    registry
        .serve_matching(&facts, Duration::from_millis(50), &|_| {
            noticed.store(true, Ordering::SeqCst);
        })
        .expect("serve_matching");
    assert!(FACTORY.endpoint.controller_called.load(Ordering::SeqCst));
    assert!(noticed.load(Ordering::SeqCst));

    registry
        .connect_readonly_matching(&facts)
        .expect("connect_readonly_matching");
    assert!(FACTORY.endpoint.inspection_called.load(Ordering::SeqCst));

    let session = registry.select(Some(FACTORY.id())).expect("select");
    assert!(session.support_tier().is_experimental());
    assert_eq!(session.primary_identity_field(), IdentityField::AppId);
    assert_eq!(session.executable_name(42).as_deref(), Some("kitty"));
    assert_eq!(session.executable_name(99), None);

    let pkg = registry.package_for(&facts).expect("package_for");
    assert_eq!(pkg.inspect(Path::new("/tmp")), PackageStatus::Connected);

    assert_eq!(registry.resolve_slug("fake_wayland"), Some(FACTORY.id()));
    assert_eq!(registry.resolve_slug("  FAKE-WAYLAND "), Some(FACTORY.id()));
    assert_eq!(registry.resolve_slug(""), None);
    assert_eq!(registry.resolve_slug("unknown"), None);

    let attestor = UidAttestor(1000);
    assert_eq!(attestor.attest(&1000), Ok(()));
    assert!(matches!(
        attestor.attest(&1001),
        Err(PeerRefusal::ForeignUid {
            peer_uid: 1001,
            expected_uid: 1000
        })
    ));

    assert_eq!(DefaultSettle.settle_budgets(), SettleBudgets::DEFAULT);
}

#[test]
fn executable_name_parser_keeps_native_path_semantics() {
    assert_eq!(
        executable_name("/usr/bin/firefox").as_deref(),
        Some("firefox")
    );
    assert_eq!(
        executable_name(r"C:\Windows\System32\notepad.exe").as_deref(),
        Some("notepad.exe")
    );
    assert_eq!(
        executable_name("/usr/bin/firefox (deleted)").as_deref(),
        Some("firefox")
    );
    assert_eq!(executable_name(""), None);
    assert_eq!(executable_name("/usr/bin/"), None);
    assert_eq!(executable_name(r"C:\Windows\"), None);
}

#[test]
fn session_without_naming_capability_reports_no_executable_name() {
    static NO_NAMING: NoNamingFactory = NoNamingFactory;
    let registry = BackendRegistry::new().register(&NO_NAMING);
    let session = registry.select(Some(NO_NAMING.id())).expect("select");
    assert_eq!(session.executable_name(42), None);
}
