// SPDX-License-Identifier: GPL-3.0-or-later
//! Facet forwarding through session wrappers.
//!
//! A wrapper that decorates a driver must not silently drop a facet the
//! driver it wraps exposes: the session then refuses an operation the
//! backend actually supports. The `wrapped` seam makes a wrapper hand out
//! every facet of the driver it decorates, and `hidden_facets` names the
//! ones a wrapper still drops.

use tessera_backend::{
    BackendError, BackendEvent, Facet, OperationSet, PickerFacet, SessionDriver, Snapshot,
    WindowId, WindowInfo,
};
use tessera_backend_test_support::contract::fakes::{FacetDriver, rect};
use tessera_core::WorkspaceId;

fn hidden_facets(wrapper: &dyn SessionDriver) -> Vec<Facet> {
    use strum::VariantArray;
    let inner = wrapper.wrapped().expect("wrapper fixture");
    Facet::VARIANTS
        .iter()
        .copied()
        .filter(|facet| facet.present(inner) && !facet.present(wrapper))
        .collect()
}

fn snapshot() -> Snapshot {
    let screen = rect(0, 0, 1920, 1080);
    Snapshot {
        screen,
        active_window: None,
        windows: vec![WindowInfo {
            window: WindowId::new(0x3a_0001),
            frame: screen,
            client: screen,
            extents: None,
            state: tessera_backend_test_support::ordinary(),
            membership: WorkspaceId::new(0).into(),
            output: None,
        }],
        workspace: WorkspaceId::new(0),
        workspaces: vec![WorkspaceId::new(0)],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec!["Workspace 1".to_owned()],
        workspace_keys: Vec::new(),
        outputs: Vec::new(),
    }
}

/// The driver the wrappers decorate: it exposes every facet.
fn inner() -> FacetDriver {
    FacetDriver::new(OperationSet::all(), snapshot())
}

/// A wrapper that only knows the driver it decorates.
///
/// It implements no facet accessor: the seam forwards them all.
struct Seamed<'a> {
    inner: &'a dyn SessionDriver,
}

impl SessionDriver for Seamed<'_> {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.inner.snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.inner.events()
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.inner)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        self.inner.screen_space()
    }
}

/// A wrapper that drops the picker facet.
///
/// It forwards every other facet through the seam and takes the picker over
/// with an absent handle, so the session refuses a pick the driver it wraps
/// supports.
struct Dropping<'a> {
    inner: &'a dyn SessionDriver,
}

impl SessionDriver for Dropping<'_> {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.inner.snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.inner.events()
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        None
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.inner)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        self.inner.screen_space()
    }
}

#[test]
fn a_wrapper_that_only_knows_its_inner_exposes_every_facet() {
    let inner = inner();
    let wrapper = Seamed { inner: &inner };

    assert!(wrapper.picker().is_some());
    assert!(wrapper.geometry_request().is_some());
    assert!(wrapper.decorations().is_some());
    assert!(wrapper.inspection().is_some());
}

#[test]
fn a_wrapper_that_only_knows_its_inner_drops_no_facet() {
    let inner = inner();
    let wrapper = Seamed { inner: &inner };

    assert_eq!(hidden_facets(&wrapper), Vec::<Facet>::new());
}

#[test]
fn a_wrapper_that_drops_a_facet_is_detected() {
    let inner = inner();
    let wrapper = Dropping { inner: &inner };

    assert_eq!(hidden_facets(&wrapper), vec![Facet::Picker]);
}
