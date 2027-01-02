// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tessera_backend::facets::{ApplicationName, ScreenSpace};
use tessera_backend::registry::Probe;
use tessera_backend::{BackendError, BackendFactory, BackendSlug, SessionDriver};

static NAMES: AtomicUsize = AtomicUsize::new(0);
static EXECUTABLES: AtomicUsize = AtomicUsize::new(0);
struct Factory;
struct Driver(Box<dyn SessionDriver>);
static FACTORY: Factory = Factory;

impl BackendFactory for Factory {
    fn id(&self) -> BackendSlug {
        BackendSlug::new("naming-test")
    }
    fn probe(&self) -> Probe {
        tessera_app_test_support::ISOLATED_FACTORY.probe()
    }
    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Driver(
            tessera_app_test_support::ISOLATED_FACTORY.open(probe)?,
        )))
    }
}
impl SessionDriver for Driver {
    fn snapshot(&self) -> Result<tessera_backend::Snapshot, BackendError> {
        self.0.snapshot()
    }
    fn events(&self) -> Result<Vec<tessera_backend::BackendEvent>, BackendError> {
        self.0.events()
    }
    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }
    fn screen_space(&self) -> ScreenSpace {
        self.0.screen_space()
    }
    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.0.as_ref())
    }
    fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        Some(self)
    }
}
impl ApplicationName for Driver {
    fn application_name(&self, _pid: Option<u32>, id: &str) -> Option<String> {
        NAMES.fetch_add(1, Ordering::SeqCst);
        (id != "missing").then(|| format!("name-{id}"))
    }
    fn executable_name(&self, pid: u32) -> Option<String> {
        EXECUTABLES.fetch_add(1, Ordering::SeqCst);
        Some(format!("process-{pid}"))
    }
}

#[test]
fn window_names_follow_identity_and_window_lifetime() {
    NAMES.store(0, Ordering::SeqCst);
    EXECUTABLES.store(0, Ordering::SeqCst);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let session = crate::wiring::session_helpers::scripted_session(path, &FACTORY);
    let mut translator = ObservationTranslator::default();
    let rect = Rect::new(0, 0, 400, 400).unwrap();
    let info = tessera_app_test_support::native_drag::window_info(WindowId::new(7), rect);
    let mut metadata = tessera_backend::WindowMetadata {
        pid: Some(10),
        class: "first".into(),
        instance: "first".into(),
        ..Default::default()
    };
    let observe = |translator: &mut ObservationTranslator,
                   meta: &tessera_backend::WindowMetadata| {
        translator.translate_window(&session.backend, &info, OutputId::new(0), None, Some(meta))
    };
    let first = observe(&mut translator, &metadata);
    assert_eq!(&*first.identity.executable, "process-10");
    assert_eq!(&*first.identity.app_names[0], "name-first");
    observe(&mut translator, &metadata);
    assert_eq!(NAMES.load(Ordering::SeqCst), 1);
    assert_eq!(EXECUTABLES.load(Ordering::SeqCst), 1);
    let before_process_change = NAMES.load(Ordering::SeqCst);
    metadata.pid = Some(11);
    assert_eq!(
        &*observe(&mut translator, &metadata).identity.executable,
        "process-11"
    );
    assert_eq!(NAMES.load(Ordering::SeqCst), before_process_change + 1);
    let before_class_change = NAMES.load(Ordering::SeqCst);
    metadata.class = "other".into();
    assert_eq!(
        &*observe(&mut translator, &metadata).identity.app_names[0],
        "name-other"
    );
    assert_eq!(NAMES.load(Ordering::SeqCst), before_class_change + 1);
    assert_eq!(
        &*observe(&mut translator, &metadata).identity.app_names[0],
        "name-other"
    );
    let before = NAMES.load(Ordering::SeqCst);
    metadata.class = "missing".into();
    metadata.instance = "missing".into();
    observe(&mut translator, &metadata);
    observe(&mut translator, &metadata);
    assert_eq!(NAMES.load(Ordering::SeqCst), before + 4);
    translator.retain_windows(|_| false);
    metadata.class = "first".into();
    metadata.instance = "first".into();
    let before = NAMES.load(Ordering::SeqCst);
    observe(&mut translator, &metadata);
    assert_eq!(NAMES.load(Ordering::SeqCst), before + 1);
}

#[test]
fn decoration_extents_are_applied_to_client_size_limits() {
    use tessera_backend::{FrameExtents, MaximumClientSize, MinimumClientSize, WindowMetadata};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let session = crate::wiring::session_helpers::scripted_session(
        path,
        &tessera_app_test_support::ISOLATED_FACTORY,
    );
    let frame = Rect::new(10, 20, 711, 506).unwrap();
    let mut info = tessera_app_test_support::native_drag::window_info(WindowId::new(7), frame);
    let metadata = WindowMetadata {
        minimum_size: Some(MinimumClientSize {
            width: 711,
            height: 478,
        }),
        maximum_size: Some(MaximumClientSize {
            width: 0,
            height: 500,
        }),
        ..Default::default()
    };
    for (extents, min_height, max_height) in [
        (Some(FrameExtents::new(0, 0, 28, 0)), 506, 528),
        (Some(FrameExtents::default()), 478, 500),
        // Not read yet: the limits of the client stand alone and no border is claimed.
        (None, 478, 500),
    ] {
        info.extents = extents;
        let observed = ObservationTranslator::default().translate_window(
            &session.backend,
            &info,
            OutputId::new(0),
            None,
            Some(&metadata),
        );
        assert_eq!(observed.extents.is_some(), extents.is_some());
        assert_eq!(observed.minimum_size.unwrap().height, min_height);
        let maximum = observed.maximum_size.unwrap();
        assert_eq!(maximum.height, max_height);
        assert_eq!(maximum.width, 0);
    }
}
