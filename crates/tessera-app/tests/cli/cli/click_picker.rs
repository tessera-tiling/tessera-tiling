// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editors' pick by click when the backend gates the pick on a
//! permission: the pick is offered at startup and works once the grant
//! arrives, with no restart.

#[allow(unused_imports)]
use crate::cli::common;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_app::wiring::click_picker;
use tessera_backend::{
    BackendError, BackendFactory, BackendOperation, PickerFacet, Probe, SessionDriver,
    UnsupportedReason,
};
use tessera_settings::NotificationStyle;
use tessera_ui::Notifier;

/// The picker facet the backend offers once the permission is granted.
struct Pick;

impl PickerFacet for Pick {
    fn begin_pick(&self) -> Result<(), BackendError> {
        Ok(())
    }
    fn cancel_pick(&self) -> Result<(), BackendError> {
        Ok(())
    }
}

struct GatedFactory {
    shared: Arc<common::Shared>,
    granted: Arc<AtomicBool>,
}

impl BackendFactory for GatedFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    /// Like macOS without Accessibility: the pick is unavailable for a permission.
    fn probe(&self) -> Probe {
        Probe::available(common::FULL_X11_OPERATIONS).with_unavailable_reasons([(
            BackendOperation::WindowPick,
            UnsupportedReason::PermissionRequired,
        )])
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(
            common::Decorated::new(common::Factory(Arc::clone(&self.shared)).open(probe)?)
                .with_picker_when(Arc::new(Pick), Arc::clone(&self.granted)),
        ))
    }
}

#[test]
fn a_pick_locked_at_startup_works_once_the_backend_unlocks() {
    let shared = Arc::new(common::Shared::default());
    let granted = Arc::new(AtomicBool::new(false));
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static GatedFactory = Box::leak(Box::new(GatedFactory {
        shared: Arc::clone(&shared),
        granted: Arc::clone(&granted),
    }));
    let fixture = common::load_fixture_in(
        tempfile::tempdir().unwrap(),
        common::CONFIG,
        None,
        shared,
        factory,
        "en",
    );
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(common::Silent),
        Rc::new(common::Silent),
    );
    let picker = click_picker(
        &Rc::new(RefCell::new(fixture.session)),
        &common::FakeRuntime::default().handle(),
        &Rc::new(Cell::new("en")),
        &Rc::new(RefCell::new(notifier)),
    )
    .expect("a pick that waits on a permission is still offered");
    let refusal = picker
        .begin(Box::new(|_| {}))
        .expect_err("locked: the pick is refused");
    let localizer = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(
        refusal,
        tessera_ui::PickStartError::NeedsPermission(
            localizer.text(tessera_app::message_ids::TILING_NEEDS_PERMISSION)
        ),
        "locked: the refusal names the Accessibility permission"
    );
    assert_eq!(
        refusal.to_string(),
        localizer.text(tessera_app::message_ids::TILING_NEEDS_PERMISSION)
    );

    granted.store(true, Ordering::SeqCst);
    picker
        .begin(Box::new(|_| {}))
        .expect("granted: the same picker starts a pick");
}
