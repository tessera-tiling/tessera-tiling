// SPDX-License-Identifier: GPL-3.0-or-later
//! Pointer facet contract: the facet is optional, and its absence is an
//! explicit unsupported result, never a point the session made up.

use tessera_backend::{
    Availability, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSession, BackendSlug, OperationSet, PointerPosition, Probe, SessionDriver, Snapshot,
};
use tessera_backend_test_support::contract::fakes::{FacetDriver, PRIMARY, required_operations};
use tessera_core::geometry::Point;

const POINTER: Point = Point::new(1500, 300);

struct Driver {
    pointer: bool,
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

    fn pointer_position(&self) -> Option<&dyn PointerPosition> {
        self.pointer.then_some(self as &dyn PointerPosition)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

impl PointerPosition for Driver {
    fn pointer(&self) -> Result<Point, BackendError> {
        Ok(POINTER)
    }
}

/// A driver that keeps every trait default: it never mentions the pointer.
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

struct Factory {
    pointer: bool,
}

impl BackendFactory for Factory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        let required = OperationSet::tiling_required();
        Probe::available(if self.pointer {
            required.with(BackendOperation::PointerRead)
        } else {
            required
        })
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Driver {
            pointer: self.pointer,
            required: required_operations(),
        }))
    }
}

static FACTORY_WITH: Factory = Factory { pointer: true };
static FACTORY_WITHOUT: Factory = Factory { pointer: false };

fn session(pointer: bool) -> BackendSession {
    let registry = BackendRegistry::new().register(if pointer {
        &FACTORY_WITH as &dyn BackendFactory
    } else {
        &FACTORY_WITHOUT as &dyn BackendFactory
    });
    registry.select(None).expect("selectable")
}

#[test]
fn a_backend_without_the_facet_reports_unsupported() {
    let without = session(false);
    assert!(matches!(
        without
            .capabilities()
            .availability(BackendOperation::PointerRead),
        Availability::Unavailable
    ));
    let error = without
        .pointer_position()
        .err()
        .expect("a pointer must not be invented without the facet");
    assert!(
        matches!(
            error,
            BackendError::UnsupportedOperation {
                operation: BackendOperation::PointerRead,
                ..
            }
        ),
        "{error:?}"
    );

    // The trait default is what makes the facet absent.
    assert!(DefaultDriver.pointer_position().is_none());
}

#[test]
fn a_backend_with_the_facet_answers_the_pointer_position() {
    let with = session(true);
    assert!(
        with.capabilities()
            .is_available(BackendOperation::PointerRead)
    );
    let point = with
        .pointer_position()
        .expect("pointer facet present")
        .pointer()
        .expect("the adapter answers");
    assert_eq!(point, POINTER);
}

#[test]
fn the_pointer_read_is_optional_and_changes_nothing() {
    assert_eq!(BackendOperation::PointerRead.as_str(), "pointer_read");
    assert!(!BackendOperation::PointerRead.is_required_for_tiling());
    assert!(!BackendOperation::PointerRead.is_mutation());
    assert!(OperationSet::all().contains(BackendOperation::PointerRead));
}
