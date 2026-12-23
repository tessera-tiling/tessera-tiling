// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared semantic contract suite for backend adapters.
//!
//! `AGENTS.md` requires every backend — the first adapter today, any future one — to
//! pass the same semantic contract before it may be reported as supported, so
//! the suite lives in the contract crate instead of in one adapter's test file.
//!
//! * [`ContractFixture`] is the session state the cases drive: one managed
//!   window, one identity the adapter does not manage, an unknown workspace and
//!   output, a chord another client already owns, optionally a window
//!   whose decorations the adapter must refuse, the deadline after which a
//!   pick ends by itself, and the [`NativeFacts`] the platform itself holds.
//!   Each adapter supplies its own fixture, from its synthetic model or from a
//!   real session.
//! * [`ContractCase`] is one facet rule and [`CASES`] is the data-driven table.
//! * [`violations`] runs every case that exercises an operation the adapter
//!   *declares* supported through its probe and exposes, so the contract never
//!   demands behaviour an adapter honestly reports as absent, and never skips
//!   an operation it declares. With the session driver in the subject it also
//!   runs [`session_violations`] and the cases that observe an effect through
//!   the inventory or the event stream: an `Applied` answer is read back.
//!
//! Rules are stated in declared-capability terms, never in protocol terms: an
//! advertised facet must answer without error and its effect must be
//! observable, while an operation with no implemented facet must fail
//! explicitly. Every rule carries a stable `facet.rule` tag so a partial or
//! lying implementation — including injected faults — is named precisely.
//!
//! The suite only reads and drives the facets it is given. It never assumes one protocol:
//! [`ContractSubject`] accepts facet trait objects, so an in-memory reference
//! driver and a live adapter run exactly the same checks.
//!
//! ```no_run
//! use tessera_backend_test_support::contract::{violations, ContractFixture, ContractSubject};
//!
//! # fn run(session: &tessera_backend::BackendSession, fixture: &ContractFixture) {
//! let subject = ContractSubject::from_driver(session.driver());
//! let found = violations(&subject, &session.capabilities(), fixture);
//! assert!(found.is_empty(), "adapter violates the semantic contract: {found:#?}");
//! # }
//! ```

use std::fmt::Debug;
use std::time::Duration;
#[cfg(any(unix, windows))]
use tessera_backend::WakeDescriptor;
use tessera_backend::WindowId;
use tessera_backend::capabilities::{BackendOperation, CapabilityReport, OperationSet};
use tessera_backend::facets::{
    DecorationFacet, GeometryRequest, GeometrySubmit, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    KeyChord, OutputEnumeration, OutputGeometry, OutputId, PickerFacet, PointerPosition,
    WindowAbove, WindowBackground, WindowFocusRead, WindowFocusRequest, WindowFullscreen,
    WindowMaximize, WindowMinimize, WindowSizeLimits, WindowSizeLimitsRead, WindowSticky,
    WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use tessera_backend::inspection::InspectionFacet;
use tessera_backend::operation::SystemClock;
use tessera_backend::registry::SessionDriver;
use tessera_backend::{FACET_OPERATIONS, Facet, for_each_facet};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect};

mod cases;
pub mod conformance;
mod decorations;
/// Test doubles shared by the integration tests of this crate.
///
/// They live in the library because every test binary uses a different subset,
/// and library items are never reported as dead code.
pub mod fakes;
mod focus;
mod geometry;
mod inspection;
mod model;
pub mod monitors;
mod outputs;
mod picker;
mod session;
mod shortcuts;
mod tracker;
mod workspace;
pub use self::workspace::OPAQUE_BACKGROUND;

pub use self::cases::CASES;
pub use self::geometry::{GeometryTarget, geometry_targets, geometry_violations, rect};
pub use self::inspection::{
    inspection_violations, no_display_violations, unreadable_frame_violations,
    window_state_violations,
};
pub use self::model::{
    classified_error_violations, confirm_violations, confirmation_violations,
    derived_capability_violations, derived_capability_violations_of, events_loss_violations,
    events_order_violations, focus_noop_violations, inventory_eligibility_violations,
    session_permission_violations, session_restart_violations,
};
pub use self::outputs::{
    output_identity_violations, output_violations, reserved_edge_violations, rotation_violations,
    unreported_rotation_violations,
};
pub use self::picker::picker_violations;
pub use self::session::{
    Timeline, declaration_mismatches, event_without_wake_violations,
    event_without_wake_violations_on, exposed_operations, factory_declaration_mismatches,
    session_violations,
};
pub use self::shortcuts::{chord, shortcut_violations};
pub use self::tracker::tombstone_resync_violations;

/// Session state the contract cases drive.
///
/// Adapters build it from their own inventory: a synthetic model in a unit
/// test, or the selected session's own snapshot in an integration test.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContractFixture {
    /// A window the adapter manages and may move.
    pub window: WindowId,
    /// A window identity the adapter does not manage (destroyed or unknown).
    pub gone_window: WindowId,
    /// A workspace identity outside the adapter's workspace list.
    pub unknown_workspace: WorkspaceId,
    /// An output identity the adapter does not report.
    pub unknown_output: OutputId,
    /// A chord another client in the same session already owns.
    pub occupied_chord: KeyChord,
    /// A managed window whose decorations the adapter must refuse (a
    /// client-side-decorated one, say), when the session has one.
    pub refused_window: Option<WindowId>,
    /// How long a pick waits for a click before it ends by itself, when the
    /// adapter has such a deadline; the picker case then waits it out.
    pub pick_timeout: Option<Duration>,
    /// What the platform itself holds for this session, which every observation case compares
    /// the adapter's report with.
    pub native: NativeFacts,
}

/// The state of the fixture session as the platform itself holds it, read by the harness from its
/// fake's own state or, in a live session, natively and never through the adapter under test.
///
/// An observation case compares what the adapter reports with these values, so a read that merely
/// answers proves nothing. `None` is a value the platform has no native read of: a case that needs
/// it reports the observation as not judged, never as passed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeFacts {
    /// The frame of the fixture's `window`.
    pub frame: Option<Rect>,
    /// The window that owns focus; `Some(None)` when no window does.
    pub focused: Option<Option<WindowId>>,
    /// The pointer position.
    pub pointer: Option<Point>,
    /// The size limits of the fixture's `window`.
    pub size_limits: Option<WindowSizeLimits>,
    /// The frame of every connected output, in any order.
    pub output_frames: Option<Vec<Rect>>,
    /// The workspaces, in the platform's order.
    pub workspaces: Option<Vec<WorkspaceId>>,
    /// The active workspace.
    pub active_workspace: Option<WorkspaceId>,
}

impl NativeFacts {
    /// The facts of a fixture that feeds no observation case (a shortcut, picker or inspection
    /// check alone): every observation it were given would be reported as not judged.
    pub const UNREAD: Self = Self {
        frame: None,
        focused: None,
        pointer: None,
        size_limits: None,
        output_frames: None,
        workspaces: None,
        active_workspace: None,
    };
}

/// Whether a descriptor is readable (a handle signaled) right now, without
/// blocking.
///
/// The contract crate polls nothing itself (it depends on no system crate),
/// so the adapter's test hands in its own probe.
#[cfg(any(unix, windows))]
pub type Readiness = fn(WakeDescriptor<'_>) -> bool;

/// Whether the session can announce pending work right now, without blocking.
///
/// A target with neither descriptors nor handles exposes none, so the probe
/// takes no descriptor there and the caller polls at a fixed rate.
#[cfg(not(any(unix, windows)))]
pub type Readiness = fn() -> bool;

macro_rules! subject_struct {
    ($($(#[$doc:meta])* $variant:ident => $method:ident: $facet:ident,
        $unsupported:ident, [$($operation:ident),+];)*) => {
        /// Atomic operation objects a contract run drives.
        #[derive(Clone, Copy, Default)]
        pub struct ContractSubject<'a> {
            pub driver: Option<&'a dyn SessionDriver>,
            /// The separate minimized window owned by the fixture population.
            pub minimized_window: Option<WindowId>,
            pub readiness: Option<Readiness>,
            /// The time the cases wait on; the system clock when absent.
            pub timeline: Option<&'a dyn Timeline>,
            /// Operations the session satisfies through its own contract — the
            /// inventory and the event stream — instead of through a separate handle.
            pub session_operations: OperationSet,
            $(pub $method: Option<&'a dyn $facet>,)*
        }

        impl<'a> ContractSubject<'a> {
            pub fn from_driver(driver: &'a dyn SessionDriver) -> Self {
                Self {
                    driver: Some(driver),
                    minimized_window: None,
                    readiness: None,
                    timeline: None,
                    session_operations: driver.session_operations(),
                    $($method: driver.$method(),)*
                }
            }

            /// Whether the subject holds the handle of `facet`.
            fn has(&self, facet: Facet) -> bool {
                match facet {
                    $(Facet::$variant => self.$method.is_some()),*
                }
            }
        }
    };
}

for_each_facet!(subject_struct);

impl<'a> ContractSubject<'a> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_readiness(self, readiness: Readiness) -> Self {
        Self {
            readiness: Some(readiness),
            ..self
        }
    }

    /// Waits on `timeline` instead of the system clock.
    pub fn with_timeline(self, timeline: &'a dyn Timeline) -> Self {
        Self {
            timeline: Some(timeline),
            ..self
        }
    }

    fn timeline(&self) -> &'a dyn Timeline {
        self.timeline.unwrap_or(&SystemClock)
    }

    /// Whether the session serves `operation`: through its own contract
    /// (`session_operations`), or through a held handle whose
    /// [`FACET_OPERATIONS`] row names it. A handle serves *all* the operations
    /// of its row. The inventory and window-geometry operations are in no row:
    /// they come through `session_operations`, never by the mere presence of
    /// a driver.
    pub fn implements(&self, operation: BackendOperation) -> bool {
        self.session_operations.contains(operation)
            || FACET_OPERATIONS
                .iter()
                .any(|(facet, operations)| operations.contains(&operation) && self.has(*facet))
    }
}

/// One facet rule.
#[derive(Clone, Copy)]
pub struct ContractCase {
    /// The conformance check this case is.
    pub id: conformance::Check,
    /// The operation whose advertisement selects this case.
    pub operation: BackendOperation,
    /// Operations the very same check exercises as well: one placement proves
    /// the move and the resize of the same frame. Declaring any of them
    /// selects the case, so an operation is never skipped for lack of another.
    pub also_covers: &'static [BackendOperation],
    /// Stable `<rule>` tag prefix; faults are named with the same prefix.
    pub rule: &'static str,
    /// The check itself; returns one entry per broken invariant.
    pub check: fn(&ContractSubject<'_>, &ContractFixture) -> Vec<String>,
}

impl ContractCase {
    /// Every operation the check exercises.
    pub(crate) fn covers(&self) -> impl Iterator<Item = BackendOperation> + '_ {
        std::iter::once(self.operation).chain(self.also_covers.iter().copied())
    }
}

/// Runs every case that exercises an operation the adapter declares supported.
///
/// Every advertised operation, with or without a case in [`CASES`], must also
/// be exposed by the session; a capability report that claims an operation
/// the driver cannot hand out is itself a violation
/// (`<operation>.operation-missing`).
pub fn violations(
    subject: &ContractSubject<'_>,
    capabilities: &CapabilityReport,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = operation_violations(subject, capabilities);
    for case in CASES {
        let selected = case
            .covers()
            .any(|operation| capabilities.is_available(operation) && subject.implements(operation));
        if selected {
            found.extend((case.check)(subject, fixture));
        }
    }
    if let Some(driver) = subject.driver {
        found.extend(session_violations(driver));
    }
    found
}

/// `<operation>.operation-missing` for every advertised operation the session does not serve.
pub(crate) fn operation_violations(
    subject: &ContractSubject<'_>,
    capabilities: &CapabilityReport,
) -> Vec<String> {
    BackendOperation::ALL
        .into_iter()
        .filter(|operation| {
            capabilities.is_available(*operation) && !subject.implements(*operation)
        })
        .map(|operation| format!("{}.operation-missing", operation.as_str()))
        .collect()
}
