// SPDX-License-Identifier: GPL-3.0-or-later
//! Decorations facet contract: the facet is optional, and its absence is an
//! explicit unsupported result, never a success.

use std::sync::Mutex;

use tessera_backend::{
    Availability, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSession, BackendSlug, DecorationFacet, DecorationOutcome, DecorationRefusal,
    Decorations, OperationResult, OperationSet, Probe, SessionDriver, Snapshot, WindowId,
    validate_required_operations,
};
use tessera_backend_test_support::contract::fakes::{FacetDriver, PRIMARY, required_operations};

const WINDOW: WindowId = WindowId::new(0x4a0_0001);
/// A window the adapter with the facet refuses, for the reason it names.
const REFUSED: WindowId = WindowId::new(0x4a0_0002);

/// Every request the adapter with the facet received, in order.
static REQUESTS: Mutex<Vec<(WindowId, Decorations)>> = Mutex::new(Vec::new());

struct Driver {
    decorations: bool,
    required: FacetDriver,
}

impl SessionDriver for Driver {
    fn session_operations(&self) -> OperationSet {
        self.required.session_operations()
    }
    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(&self.required)
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::malformed("snapshot", "not needed here"))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn decorations(&self) -> Option<&dyn DecorationFacet> {
        self.decorations.then_some(self as &dyn DecorationFacet)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

impl DecorationFacet for Driver {
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        if window == REFUSED {
            return Err(BackendError::DecorationsRefused {
                window,
                reason: DecorationRefusal::Fullscreen,
            });
        }
        REQUESTS
            .lock()
            .expect("request log")
            .push((window, decorations));
        Ok(OperationResult::Applied {
            observed: DecorationOutcome::Executed {
                window,
                decorations,
            },
            at: std::time::Instant::now(),
        })
    }
}

/// A driver that keeps every trait default: it never mentions decorations.
struct DefaultDriver;

impl SessionDriver for DefaultDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::malformed("snapshot", "not needed here"))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

pub(crate) struct Factory {
    decorations: bool,
}

impl BackendFactory for Factory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        let required = OperationSet::tiling_required();
        Probe::available(if self.decorations {
            required
                .with(BackendOperation::DecorationRead)
                .with(BackendOperation::DecorationSet)
        } else {
            required
        })
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Driver {
            decorations: self.decorations,
            required: required_operations(),
        }))
    }
}

pub(crate) static FACTORY_WITH: Factory = Factory { decorations: true };
pub(crate) static FACTORY_WITHOUT: Factory = Factory { decorations: false };

fn session(decorations: bool) -> BackendSession {
    let registry = BackendRegistry::new().register(if decorations {
        &FACTORY_WITH as &dyn BackendFactory
    } else {
        &FACTORY_WITHOUT as &dyn BackendFactory
    });
    registry.select(None).expect("selectable")
}

#[test]
fn a_backend_without_decorations_reports_unsupported_not_success() {
    let without = session(false);
    match without
        .capabilities()
        .availability(BackendOperation::DecorationRead)
    {
        Availability::Unavailable => {}
        other => panic!("expected an unsupported decorations facet, got {other:?}"),
    }
    let error = without
        .decorations()
        .err()
        .expect("hiding decorations must not be offered without the facet");
    assert_eq!(error.operation(), Some(BackendOperation::DecorationSet));
    assert!(
        matches!(
            error,
            BackendError::UnsupportedOperation {
                operation: BackendOperation::DecorationSet,
                ..
            }
        ),
        "{error:?}"
    );

    // The trait default is what makes the facet absent.
    assert!(DefaultDriver.decorations().is_none());

    // With the facet, both requests reach the adapter instead of a stub.
    let with_facet = session(true);
    assert!(
        with_facet
            .capabilities()
            .is_available(BackendOperation::DecorationRead)
    );
    let facet = with_facet.decorations().expect("decorations facet present");
    facet
        .set_decorations(WINDOW, Decorations::Hidden)
        .expect("the adapter hides");
    facet
        .set_decorations(WINDOW, Decorations::Restored)
        .expect("the adapter restores");
    assert_eq!(
        *REQUESTS.lock().expect("request log"),
        vec![
            (WINDOW, Decorations::Hidden),
            (WINDOW, Decorations::Restored)
        ]
    );
}

#[test]
fn decorations_is_optional_and_not_required() {
    assert!(BackendOperation::ALL.contains(&BackendOperation::DecorationRead));
    assert!(!BackendOperation::TILING_REQUIRED.contains(&BackendOperation::DecorationRead));
    assert!(!BackendOperation::TILING_REQUIRED.contains(&BackendOperation::DecorationRead));
    assert_eq!(BackendOperation::DecorationRead.as_str(), "decoration_read");
    assert!(OperationSet::all().contains(BackendOperation::DecorationRead));

    let required = OperationSet::tiling_required();
    assert_eq!(required.missing_tiling_requirements(), Vec::new());
    assert_eq!(validate_required_operations(PRIMARY, required), Ok(()));

    // A session without the facet is still selected; the gap is reported.
    let session = session(false);
    assert!(
        session
            .capabilities()
            .unavailable()
            .contains(&BackendOperation::DecorationRead)
    );
    assert!(
        session
            .capabilities()
            .describe()
            .contains("decoration_read=unavailable")
    );
}

#[test]
fn a_refused_window_is_distinguishable_from_an_absent_facet() {
    let absent = session(false)
        .decorations()
        .err()
        .expect("no facet without the capability");
    let refused = session(true)
        .decorations()
        .expect("decorations facet present")
        .set_decorations(REFUSED, Decorations::Hidden)
        .expect_err("the adapter refuses this window");

    assert!(matches!(
        absent,
        BackendError::UnsupportedOperation {
            operation: BackendOperation::DecorationSet,
            ..
        }
    ));
    assert_eq!(
        refused,
        BackendError::DecorationsRefused {
            window: REFUSED,
            reason: DecorationRefusal::Fullscreen,
        }
    );
    // Only the missing facet disables the action; a refusal is per window.
    assert_eq!(absent.operation(), Some(BackendOperation::DecorationSet));
    assert_eq!(refused.operation(), None);
    assert_ne!(absent, refused);
}

#[test]
fn only_a_fullscreen_refusal_is_transient() {
    for (reason, permanent) in [
        (DecorationRefusal::ClientSide, true),
        (DecorationRefusal::Shaped, true),
        (DecorationRefusal::WindowType, true),
        (DecorationRefusal::Fullscreen, false),
    ] {
        assert_eq!(reason.is_permanent(), permanent, "{reason:?}");
    }
    assert_eq!(DecorationRefusal::ALL.len(), 4);
}

/// An adapter that keeps the default `restore_all` and records each restore.
struct OneByOne {
    restored: Mutex<Vec<WindowId>>,
}

impl DecorationFacet for OneByOne {
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        assert_eq!(decorations, Decorations::Restored);
        if window == REFUSED {
            return Err(BackendError::WindowGone { window });
        }
        self.restored.lock().expect("restore log").push(window);
        Ok(OperationResult::Applied {
            observed: DecorationOutcome::Executed {
                window,
                decorations,
            },
            at: std::time::Instant::now(),
        })
    }
}

#[test]
fn restoring_many_windows_defaults_to_one_restore_each_in_order() {
    let facet = OneByOne {
        restored: Mutex::new(Vec::new()),
    };
    let other = WindowId::new(0x4a0_0003);

    let results = facet.restore_all(&[WINDOW, REFUSED, other]);

    // One result per window, in the order given; a failure stops nothing.
    assert_eq!(results.len(), 3);
    assert!(matches!(
        results[0],
        Ok(OperationResult::Applied {
            observed: DecorationOutcome::Executed {
                window: WINDOW,
                decorations: Decorations::Restored,
            },
            ..
        })
    ));
    assert!(matches!(
        results[1],
        Err(BackendError::WindowGone { window }) if window == REFUSED
    ));
    assert!(matches!(
        results[2],
        Ok(OperationResult::Applied {
            observed: DecorationOutcome::Executed {
                decorations: Decorations::Restored,
                ..
            },
            ..
        })
    ));
    assert_eq!(
        *facet.restored.lock().expect("restore log"),
        vec![WINDOW, other]
    );
    assert!(facet.restore_all(&[]).is_empty());
}

#[test]
fn a_hide_needs_the_border_gone_and_a_restore_no_border_tessera_removed() {
    let window = tessera_backend::WindowId::new(3);
    let confirm = |decorations, hidden, ours| {
        DecorationOutcome::confirm(window, decorations, hidden, ours, false).is_some()
    };
    assert!(confirm(Decorations::Hidden, true, false));
    assert!(!confirm(Decorations::Hidden, false, true));
    assert!(!confirm(Decorations::Restored, true, true));
    // A border someone else removed is not Tessera's to give back.
    assert!(confirm(Decorations::Restored, true, false));
    assert!(confirm(Decorations::Restored, false, true));
    assert_eq!(
        DecorationOutcome::confirm(window, Decorations::Hidden, true, true, true)
            .map(|outcome| outcome.is_noop()),
        Some(true)
    );
}

#[test]
fn a_border_that_stays_after_a_hide_is_a_client_side_refusal() {
    let unconfirmed = OperationResult::<DecorationOutcome>::unconfirmed;
    assert_eq!(
        DecorationOutcome::settled(unconfirmed(), true),
        OperationResult::Denied {
            reason: tessera_backend::DiagnosticCode::ClientSideDecoratedRefused
        }
    );
    assert_eq!(
        DecorationOutcome::settled(unconfirmed(), false),
        unconfirmed()
    );
}

#[test]
fn a_refusal_depends_on_the_direction_asked_for() {
    use tessera_backend::DiagnosticCode;
    let window = tessera_backend::WindowId::new(3);
    let denied = |decorations, reason| {
        DecorationOutcome::answer(window, decorations, OperationResult::Denied { reason })
    };
    let refused = |result| match result {
        Err(BackendError::DecorationsRefused { reason, .. }) => Some(reason),
        _ => None,
    };
    for decorations in [Decorations::Hidden, Decorations::Restored] {
        assert_eq!(
            refused(denied(
                decorations,
                DiagnosticCode::ClientSideDecoratedRefused
            )),
            Some(DecorationRefusal::ClientSide)
        );
    }
    assert_eq!(
        refused(denied(
            Decorations::Hidden,
            DiagnosticCode::WindowFullscreen
        )),
        Some(DecorationRefusal::Fullscreen)
    );
    assert!(matches!(
        denied(Decorations::Restored, DiagnosticCode::WindowFullscreen),
        Ok(result) if result == OperationResult::unconfirmed()
    ));
    assert!(matches!(
        denied(Decorations::Hidden, DiagnosticCode::WindowNotFound),
        Ok(OperationResult::Denied { .. })
    ));
}
#[test]
fn decoration_write_is_selected_from_neutral_facts() {
    assert!(Decorations::Hidden.reached(true, false));
    assert!(!Decorations::Hidden.reached(false, true));
    assert!(Decorations::Restored.reached(true, false));
    assert!(!Decorations::Restored.reached(true, true));

    assert_eq!(
        Decorations::Hidden.write_refusal(false, false),
        Some(DecorationRefusal::ClientSide)
    );
    assert_eq!(Decorations::Restored.write_refusal(false, false), None);
    for decorations in [Decorations::Hidden, Decorations::Restored] {
        assert_eq!(
            decorations.write_refusal(true, true),
            Some(DecorationRefusal::Fullscreen)
        );
    }
}
