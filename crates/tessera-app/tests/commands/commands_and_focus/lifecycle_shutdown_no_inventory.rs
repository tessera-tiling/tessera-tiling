// SPDX-License-Identifier: GPL-3.0-or-later
//! Quitting while the display is asleep: the backend has no inventory, so
//! there is nothing to restore and shutdown is not an error.

#[allow(unused_imports)]
use crate::commands_and_focus::common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_app::wiring::{Input, Reply};
use tessera_backend::{BackendError, BackendEvent, BackendFactory, Probe, SessionDriver};
use tessera_core::backoff::BACKEND_FAILURE_LIMIT;

struct AsleepFactory {
    shared: Arc<common::Shared>,
    asleep: Arc<AtomicBool>,
}

impl BackendFactory for AsleepFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Probe::available(common::FULL_X11_OPERATIONS)
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let asleep = Arc::clone(&self.asleep);
        Ok(Box::new(
            common::Decorated::new(common::Factory(Arc::clone(&self.shared)).open(probe)?)
                .on_snapshot(move |inner| {
                    if asleep.load(Ordering::SeqCst) {
                        Err(BackendError::NoInventory)
                    } else {
                        inner.snapshot()
                    }
                }),
        ))
    }
}

#[test]
fn shutdown_without_inventory_has_nothing_to_restore() {
    let shared = Arc::new(common::Shared::default());
    let asleep = Arc::new(AtomicBool::new(false));
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static AsleepFactory = Box::leak(Box::new(AsleepFactory {
        shared: Arc::clone(&shared),
        asleep: Arc::clone(&asleep),
    }));
    let mut fx = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        common::CONFIG,
        None,
        shared,
        factory,
        "en",
    );

    asleep.store(true, Ordering::SeqCst);
    let response = fx
        .session
        .handle(Input::Action("restore-window-positions".into()));
    response.result.unwrap();
    assert_eq!(response.feedback.len(), 1);
    assert!(response.feedback[0].text.contains("Try again"));
    assert!(!fx.session.state().policy.tiling_enabled);

    fx.session.handle(Input::Shutdown).result.unwrap();
}

/// More polls than the controller's failure limit, with no display listed.
const ASLEEP_POLLS: usize = 2 * BACKEND_FAILURE_LIMIT as usize;

#[test]
fn a_long_display_sleep_is_not_a_backend_failure_and_tiling_resumes() {
    let shared = Arc::new(common::Shared::default());
    let asleep = Arc::new(AtomicBool::new(false));
    let factory: &'static AsleepFactory = Box::leak(Box::new(AsleepFactory {
        shared: Arc::clone(&shared),
        asleep: Arc::clone(&asleep),
    }));
    let mut fx = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        common::CONFIG,
        None,
        shared,
        factory,
        "en",
    );
    let clock = fx.manual_clock();
    fx.shared.take();

    asleep.store(true, Ordering::SeqCst);
    for poll in 0..ASLEEP_POLLS {
        let handled = fx.session.handle(Input::Tick);
        match handled.result {
            Ok(Reply::Ticked { inventory_failure }) => assert_eq!(
                inventory_failure, None,
                "poll {poll}: no display is a state to wait out, not a failure"
            ),
            other => panic!("poll {poll}: unexpected {other:?}"),
        }
    }

    // The display returns with every window off its planned frame.
    let mut inventory = common::snapshot();
    for window in &mut inventory.windows {
        window.frame = common::off_plan_frame();
        window.client = window.frame;
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    asleep.store(false, Ordering::SeqCst);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    // The set of monitors has to settle before the windows are arranged again.
    clock.advance(std::time::Duration::from_secs(2));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry.starts_with("geometry:")),
        "the returned display is tiled again"
    );
}
