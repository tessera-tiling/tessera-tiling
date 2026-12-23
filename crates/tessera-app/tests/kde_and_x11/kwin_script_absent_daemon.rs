// SPDX-License-Identifier: GPL-3.0-or-later
//! The daemon on KDE Plasma Wayland while no KWin script is connected: it starts, reports
//! degraded (no operation, tiling off) and keeps running instead of exiting, then selects the
//! backend again when the script connects.

use crate::common;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tessera_app::wiring::App;
use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, BackendRegistry, BackendSlug, IntegrationKind,
    Probe, SessionDriver, UnavailableReason,
};

/// A KWin-like factory whose script is absent until `present` is set; its inspection session is
/// the dial that connects once the script is there (a failing inventory is "not yet").
struct ScriptLater {
    shared: Arc<common::Shared>,
    present: Arc<AtomicBool>,
    refusal: UnavailableReason,
}

impl BackendFactory for ScriptLater {
    fn id(&self) -> BackendSlug {
        BackendSlug::new("kwin_wayland")
    }

    fn probe(&self) -> Probe {
        if self.present.load(Ordering::SeqCst) {
            Probe::available(common::INTERACTIVE_WINDOW_OPERATIONS)
        } else {
            Probe::unavailable(self.refusal.clone())
        }
    }

    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(common::Driver(Arc::clone(&self.shared))))
    }

    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.open(&self.probe())
    }
}

/// The registry over the factory `slot` holds (one slot per test: a registry takes a `'static`
/// factory).
fn registry(
    slot: &'static OnceLock<ScriptLater>,
    shared: &Arc<common::Shared>,
    present: &Arc<AtomicBool>,
    refusal: UnavailableReason,
) -> BackendRegistry {
    BackendRegistry::new().register(slot.get_or_init(|| ScriptLater {
        shared: Arc::clone(shared),
        present: Arc::clone(present),
        refusal,
    }))
}

fn absent() -> UnavailableReason {
    UnavailableReason::IntegrationAbsent {
        kind: IntegrationKind::CompositorScript,
    }
}

fn claims_nothing(session: &App) -> bool {
    BackendOperation::ALL
        .into_iter()
        .all(|operation| !session.backend().capabilities().is_available(operation))
}

#[test]
fn the_daemon_starts_without_the_script_stays_up_and_reconnects_when_it_comes() {
    let shared = Arc::new(common::Shared::default());
    let present = Arc::new(AtomicBool::new(false));
    static FACTORY: OnceLock<ScriptLater> = OnceLock::new();
    let dir = tempfile::tempdir().unwrap();
    let (mut session, _) = App::load_with_registry(
        dir.path().join("config.yml"),
        "en",
        &registry(&FACTORY, &shared, &present, absent()),
    )
    .expect("the daemon does not exit for a script that is not connected");
    assert!(
        claims_nothing(&session),
        "degraded: no operation is claimed"
    );
    assert!(!session.state().policy.tiling_enabled, "tiling stays off");

    // Held without the script: every tick is a plain wait, never a failure or an exit.
    *shared.faults.fail_snapshot.lock().unwrap() = true;
    for _ in 0..50 {
        session.handle(common::Input::Tick).result.unwrap();
    }
    assert!(claims_nothing(&session));
    let refused = session
        .handle(common::Input::Action("enable-tiling".into()))
        .result
        .unwrap_err();
    assert_eq!(
        refused.message_id(),
        tessera_app::message_ids::AWAITING_DESKTOP,
        "a command says that the connection is still to come"
    );
    assert!(shared.take().is_empty(), "no operation reached the backend");

    // The script connects: the observer sees it, the normal selection accepts it.
    present.store(true, Ordering::SeqCst);
    *shared.faults.fail_snapshot.lock().unwrap() = false;
    session.handle(common::Input::Tick).result.unwrap();
    assert!(
        session
            .backend()
            .capabilities()
            .is_available(BackendOperation::WindowMove),
        "after the reconnect the operations are real"
    );
    session
        .handle(common::Input::Action("enable-tiling".into()))
        .result
        .expect("the same command runs once the script is there");
}

#[test]
fn a_script_that_is_incompatible_still_ends_the_daemon() {
    let shared = Arc::new(common::Shared::default());
    let present = Arc::new(AtomicBool::new(false));
    static FACTORY: OnceLock<ScriptLater> = OnceLock::new();
    let dir = tempfile::tempdir().unwrap();
    let refusal = UnavailableReason::IntegrationIncompatible {
        kind: IntegrationKind::CompositorScript,
        detail: "old script".to_owned(),
    };
    assert!(
        App::load_with_registry(
            dir.path().join("config.yml"),
            "en",
            &registry(&FACTORY, &shared, &present, refusal)
        )
        .is_err(),
        "only a script that is absent keeps the daemon waiting"
    );
}
