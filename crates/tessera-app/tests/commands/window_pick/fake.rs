// SPDX-License-Identifier: GPL-3.0-or-later
//! The fake backend of the pick tests: the picker and inspection facets the
//! common fake does not have, and the sessions opened over it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tessera_app::wiring::{App, Input};
use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendFactory, BackendOperation,
    EnvironmentDebugInfo, InspectionFacet, InspectionRequest, InspectionScope, PickerFacet, Probe,
    SessionDriver, WindowDebugInfo, WindowId,
};
use tessera_core::rules::WindowRuleSet;

use crate::window_pick::common;

/// The picker and inspection facets the common fake does not have, behind a
/// [`common::Decorated`] driver that exposes them.
struct Picking {
    shared: Arc<common::Shared>,
    /// Makes `begin_pick` fail, as another client holding the pointer would.
    refuse: Arc<AtomicBool>,
    /// Makes `begin_pick` ask for the permission the user has not granted.
    deny: Arc<AtomicBool>,
    /// What the inspection facet lists.
    inspected: Inspected,
}

impl PickerFacet for Picking {
    fn begin_pick(&self) -> Result<(), BackendError> {
        if self.deny.load(Ordering::SeqCst) {
            return Err(BackendError::PermissionRequired {
                operation: BackendOperation::WindowPick,
            });
        }
        if self.refuse.load(Ordering::SeqCst) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowPick,
                "AlreadyGrabbed",
            ));
        }
        self.shared.record("pick:begin".into());
        Ok(())
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        self.shared.record("pick:cancel".into());
        Ok(())
    }
}

impl InspectionFacet for Picking {
    fn windows(
        &self,
        _request: InspectionRequest,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        Ok(self.inspected.lock().unwrap().clone())
    }

    fn apps(
        &self,
        _scope: InspectionScope,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        Ok(Vec::new())
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Err(BackendError::malformed("environment", "not scripted"))
    }
}

struct PickingFactory {
    shared: Arc<common::Shared>,
    refuse: Arc<AtomicBool>,
    deny: Arc<AtomicBool>,
    inspected: Inspected,
}

impl BackendFactory for PickingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        // The common fake's facets plus the picker this decorator adds. The
        // fake serves no fullscreen facet, so it does not declare the
        // operation either (real fullscreen is OS-backed, per-OS work).
        Probe::available(
            common::FULL_X11_OPERATIONS
                .without(BackendOperation::WindowFullscreen)
                .with(BackendOperation::WindowInspect)
                .with(BackendOperation::WindowPick),
        )
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let picking = Arc::new(Picking {
            shared: Arc::clone(&self.shared),
            refuse: Arc::clone(&self.refuse),
            deny: Arc::clone(&self.deny),
            inspected: Arc::clone(&self.inspected),
        });
        Ok(Box::new(
            common::Decorated::new(common::Factory(Arc::clone(&self.shared)).open(probe)?)
                .on_window_metadata(|inner, window| {
                    if window == UNREADABLE_WINDOW {
                        return Err(BackendError::protocol(
                            tessera_backend::BackendOperation::WindowInspect,
                            "BadWindow",
                        ));
                    }
                    inner.window_metadata(window, None)
                })
                .with_picker(picking.clone())
                .with_inspection(picking),
        ))
    }
}

/// A session over a backend that can pick, with the common inventory.
pub(crate) fn picking_session() -> (App, Arc<common::Shared>, tempfile::TempDir) {
    let (session, shared, _refuse, dir) = refusable_picking_session();
    (session, shared, dir)
}

/// Like [`picking_session`], with the switch that makes the backend refuse to
/// start a pick.
pub(crate) fn refusable_picking_session()
-> (App, Arc<common::Shared>, Arc<AtomicBool>, tempfile::TempDir) {
    let (session, shared, refuse, _inspected, dir) = open_picking_session();
    (session, shared, refuse, dir)
}

/// A window whose metadata the fake backend cannot read.
pub(crate) const UNREADABLE_WINDOW: WindowId = WindowId::new(0xbad);

/// The windows the fake inspection facet lists.
pub(crate) type Inspected = Arc<Mutex<Vec<WindowDebugInfo>>>;

/// The picking session, with the switch that refuses a pick and the windows
/// its inspection facet lists.
pub(crate) fn open_picking_session() -> (
    App,
    Arc<common::Shared>,
    Arc<AtomicBool>,
    Inspected,
    tempfile::TempDir,
) {
    open_picking_session_in("en")
}

/// [`open_picking_session`] speaking `locale`.
pub(crate) fn open_picking_session_in(
    locale: &str,
) -> (
    App,
    Arc<common::Shared>,
    Arc<AtomicBool>,
    Inspected,
    tempfile::TempDir,
) {
    let (session, shared, refuse, _deny, inspected, dir) = open_denying_session_in(locale);
    (session, shared, refuse, inspected, dir)
}

/// [`open_picking_session_in`] with the switch that makes the pick ask for a
/// permission.
pub(crate) fn open_denying_session_in(
    locale: &str,
) -> (
    App,
    Arc<common::Shared>,
    Arc<AtomicBool>,
    Arc<AtomicBool>,
    Inspected,
    tempfile::TempDir,
) {
    let shared = Arc::new(common::Shared::default());
    let refuse = Arc::new(AtomicBool::new(false));
    let deny = Arc::new(AtomicBool::new(false));
    let inspected = Arc::new(Mutex::new(Vec::new()));
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static PickingFactory = Box::leak(Box::new(PickingFactory {
        shared: Arc::clone(&shared),
        refuse: Arc::clone(&refuse),
        deny: Arc::clone(&deny),
        inspected: Arc::clone(&inspected),
    }));
    let fixture = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        common::CONFIG,
        None,
        Arc::clone(&shared),
        factory,
        locale,
    );
    (
        fixture.session,
        shared,
        refuse,
        deny,
        inspected,
        fixture._dir,
    )
}

pub(crate) fn deliver(session: &mut App, shared: &common::Shared, event: BackendEvent) {
    shared.events.lock().unwrap().push(event);
    session.handle(Input::Tick).result.unwrap();
}

#[test]
fn the_picking_fake_exposes_exactly_what_it_declares() {
    common::assert_exposes_what_it_declares(
        "PickingFactory",
        &PickingFactory {
            shared: Arc::new(common::Shared::default()),
            refuse: Arc::new(AtomicBool::new(false)),
            deny: Arc::new(AtomicBool::new(false)),
            inspected: Inspected::default(),
        },
    );
}
