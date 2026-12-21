// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared error, capability, eligibility and focus rules: the reference double satisfies
//! each, and a lying implementation is caught with the rule's own tag.

use std::time::Instant;

use strum::VariantArray;
use tessera_backend::{
    BackendError, BackendOperation, Facet, FaultKind, FocusOutcome, GeometryOutcome,
    GeometryRequest, OperationResult, OperationSet, OutputId, Probe, WindowFacts, WindowFocusRead,
    WindowFocusRequest, WindowId, WindowState,
};
use tessera_backend_test_support::contract::fakes::{
    FACET_DRIVER_FACETS, FACET_DRIVER_OPERATIONS, FACET_DRIVER_UNIMPLEMENTED_FACETS, FacetDriver,
    PRIMARY, StubFactory, snapshot,
};
use tessera_backend_test_support::contract::{
    ContractFixture, chord, classified_error_violations, derived_capability_violations,
    derived_capability_violations_of, focus_noop_violations, inventory_eligibility_violations,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_core::observed::Observed;
use tessera_core::rules::{
    Eligibility, IneligibleReason, ManageabilityFacts, TitleKnowledge, WindowType,
};

const GONE: WindowId = WindowId::new(0xdead);

fn fixture() -> ContractFixture {
    ContractFixture {
        window: snapshot().active_window.expect("an active window"),
        gone_window: GONE,
        unknown_workspace: WorkspaceId::new(99),
        unknown_output: OutputId::new(0xdead_beef),
        occupied_chord: chord("t", true, true),
        refused_window: None,
        pick_timeout: None,
        native: driver().native(snapshot().active_window.expect("an active window")),
    }
}

fn driver() -> FacetDriver {
    FacetDriver::new(OperationSet::serving(&FACET_DRIVER_FACETS), snapshot())
}

#[test]
fn the_shared_fakes_declare_what_the_facet_table_derives() {
    // Output changes ride the event stream, outside every facet row.
    assert_eq!(
        OperationSet::serving(&FACET_DRIVER_FACETS).with(BackendOperation::OutputObserve),
        OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)
    );
    for facet in Facet::VARIANTS {
        assert_ne!(
            FACET_DRIVER_FACETS.contains(facet),
            FACET_DRIVER_UNIMPLEMENTED_FACETS.contains(facet),
            "{facet:?} is implemented xor unimplemented"
        );
    }
}

#[test]
fn a_set_is_derived_from_the_facets_a_session_hands_out() {
    for facet in Facet::VARIANTS {
        let derived = OperationSet::serving(&[*facet]);
        for operation in BackendOperation::ALL {
            assert_eq!(
                derived.contains(operation),
                operation.is_session_contract() || facet.operations().contains(&operation),
                "{facet:?} {operation}"
            );
        }
    }
    assert_eq!(
        Probe::serving(&FACET_DRIVER_FACETS).operations(),
        OperationSet::serving(&FACET_DRIVER_FACETS)
    );
}

#[test]
fn a_derived_declaration_has_no_capability_violation() {
    let factory = StubFactory {
        id: PRIMARY,
        probe: Probe::serving(&FACET_DRIVER_FACETS),
    };
    assert_eq!(
        derived_capability_violations(&factory).unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn a_declaration_that_is_not_the_derived_set_is_caught_both_ways() {
    let full = OperationSet::serving(&FACET_DRIVER_FACETS);
    let session = driver();
    assert_eq!(
        derived_capability_violations_of(full.with(BackendOperation::WindowMinimize), &session),
        ["capabilities.derived: window_minimize.declared-not-derived"]
    );
    assert_eq!(
        derived_capability_violations_of(full.without(BackendOperation::WindowPick), &session),
        ["capabilities.derived: window_pick.derived-not-declared"]
    );
}

#[test]
fn a_condition_names_why_an_unavailable_operation_is_unavailable() {
    use tessera_backend::{AvailabilityReason, CapabilityReport, IntegrationKind};

    let operations =
        OperationSet::serving(&FACET_DRIVER_FACETS).without(BackendOperation::WindowPick);
    let report = CapabilityReport::from_operations(operations).with_conditions(&[
        (
            BackendOperation::WindowPick,
            AvailabilityReason::IntegrationAbsent {
                kind: IntegrationKind::ShellExtension,
            },
        ),
        // An available operation keeps no condition.
        (
            BackendOperation::WindowMove,
            AvailabilityReason::ProfileUnsupported,
        ),
    ]);
    assert_eq!(
        report.condition(BackendOperation::WindowPick),
        Some(&AvailabilityReason::IntegrationAbsent {
            kind: IntegrationKind::ShellExtension
        })
    );
    assert_eq!(report.condition(BackendOperation::WindowMove), None);
    let probe = Probe::serving(&FACET_DRIVER_FACETS).with_conditions([(
        BackendOperation::WindowPick,
        AvailabilityReason::PermissionMissing,
    )]);
    assert_eq!(
        probe.conditions(),
        [(
            BackendOperation::WindowPick,
            AvailabilityReason::PermissionMissing
        )]
    );
}

/// A focus facet that never knows whether the window already owned focus.
struct AlwaysMoves(FacetDriver);

impl WindowFocusRead for AlwaysMoves {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        self.0.focused()
    }
}

impl WindowFocusRequest for AlwaysMoves {
    fn warp_pointer(
        &self,
        _window: tessera_core::layout::WindowId,
    ) -> Result<
        tessera_backend::OperationResult<tessera_backend::WarpOutcome>,
        tessera_backend::BackendError,
    > {
        Ok(tessera_backend::OperationResult::Unsupported {
            reason: tessera_backend::DiagnosticCode::OperationAbsent,
        })
    }
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: FocusOutcome::Executed { window },
            at: Instant::now(),
        })
    }
}

#[test]
fn focusing_the_focused_window_is_a_no_op_and_a_double_that_cannot_tell_is_caught() {
    let double = driver();
    assert_eq!(
        focus_noop_violations(&double, &double, &fixture()),
        Vec::<String>::new()
    );
    let moves = AlwaysMoves(driver());
    assert_eq!(
        focus_noop_violations(&moves, &moves, &fixture()),
        ["focus.noop.reported-executed"]
    );
}

/// Refuses every request on a vanished window the way `error` says.
struct RefusesGone(fn(WindowId) -> BackendError);

impl WindowFocusRequest for RefusesGone {
    fn warp_pointer(
        &self,
        _window: tessera_core::layout::WindowId,
    ) -> Result<
        tessera_backend::OperationResult<tessera_backend::WarpOutcome>,
        tessera_backend::BackendError,
    > {
        Ok(tessera_backend::OperationResult::Unsupported {
            reason: tessera_backend::DiagnosticCode::OperationAbsent,
        })
    }
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        Err((self.0)(window))
    }
}

impl GeometryRequest for RefusesGone {
    fn request(
        &self,
        window: WindowId,
        _target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        Err((self.0)(window))
    }
}

#[test]
fn a_vanished_window_must_fail_as_a_transient_error() {
    let fixture = fixture();
    let gone = RefusesGone(|window| BackendError::WindowGone { window });
    assert_eq!(
        classified_error_violations(Some(&gone), Some(&gone), &fixture),
        Vec::<String>::new()
    );
    let timeout = RefusesGone(|_| {
        BackendError::fault(BackendOperation::WindowMove, FaultKind::Timeout, "no reply")
    });
    assert_eq!(
        classified_error_violations(Some(&timeout), Some(&timeout), &fixture),
        Vec::<String>::new()
    );
    let refused =
        RefusesGone(|_| BackendError::protocol(BackendOperation::WindowMove, "BadWindow"));
    assert_eq!(
        classified_error_violations(Some(&refused), Some(&refused), &fixture),
        [
            "errors.classified: focus.vanished-window-is-Refused",
            "errors.classified: geometry.vanished-window-is-Refused",
        ]
    );
}

#[test]
fn a_snapshot_lists_only_manageable_windows() {
    let snapshot = snapshot();
    let listed = snapshot.windows[0].window;
    let titled = ManageabilityFacts {
        visible: true,
        title: TitleKnowledge::Present,
        ..ManageabilityFacts::default()
    };
    assert_eq!(
        inventory_eligibility_violations(&snapshot, |_| titled),
        Vec::<String>::new()
    );
    let dock = ManageabilityFacts {
        window_type: Some(WindowType::Dock),
        ..titled
    };
    assert_eq!(
        inventory_eligibility_violations(&snapshot, |_| dock),
        [format!(
            "inventory.eligibility: window {} is listed but ineligible (non_tileable_type)",
            listed.raw()
        )]
    );
    assert_eq!(
        dock.eligibility(),
        Eligibility::Ineligible(IneligibleReason::NonTileableType)
    );
    // A listed modal that holds its application's input is unmanaged by report, not by
    // omission: the snapshot's modal flag exempts its ineligible facts.
    let mut modal_snapshot = snapshot.clone();
    modal_snapshot.windows[0].state = WindowState::observed(WindowFacts {
        iconic: Observed::Known(false),
        fullscreen: Observed::Known(false),
        maximized: Observed::Known(false),
        modal: Observed::Known(true),
        sticky: Observed::Known(false),
        off_space: Observed::Known(false),
        fixed_size: Observed::Known(false),
    });
    let transient = ManageabilityFacts {
        transient: true,
        ..titled
    };
    assert_eq!(
        transient.eligibility(),
        Eligibility::Ineligible(IneligibleReason::Transient)
    );
    assert_eq!(
        inventory_eligibility_violations(&modal_snapshot, |_| transient),
        Vec::<String>::new()
    );
    // The same facts with no modal flag in the snapshot still violate.
    assert_eq!(
        inventory_eligibility_violations(&snapshot, |_| transient),
        [format!(
            "inventory.eligibility: window {} is listed but ineligible (transient)",
            listed.raw()
        )]
    );
    // An undecided title is no reported unmanaged reason, modal flag or not.
    let unknown = ManageabilityFacts {
        title: TitleKnowledge::Unknown,
        ..titled
    };
    assert_eq!(unknown.eligibility(), Eligibility::Undecided);
    assert_eq!(
        inventory_eligibility_violations(&modal_snapshot, |_| unknown),
        [format!(
            "inventory.eligibility: window {} is listed with an undecided title",
            listed.raw()
        )]
    );
}

mod lifecycle {
    use std::time::Duration;
    use tessera_backend::pipeline::EventPipeline;
    use tessera_backend_test_support::contract::{
        events_loss_violations, events_order_violations, session_permission_violations,
        session_reconnect_violations, session_restart_violations,
    };
    use tessera_core::backoff::BackoffPolicy;

    #[test]
    fn the_pipeline_satisfies_every_lifecycle_case() {
        let none = Vec::<String>::new();
        assert_eq!(events_order_violations(&EventPipeline::new()), none);
        assert_eq!(events_loss_violations(&EventPipeline::new()), none);
        assert_eq!(session_restart_violations(&EventPipeline::new()), none);
        assert_eq!(session_permission_violations(&EventPipeline::new()), none);
        assert_eq!(
            session_reconnect_violations(
                &tessera_backend_test_support::FakeClock::new(),
                BackoffPolicy::fixed(Duration::from_millis(50))
            ),
            none
        );
    }

    #[test]
    fn a_pipeline_that_was_already_restarted_is_still_judged_by_the_outcome() {
        // The checkers read the outcome, not the starting epoch.
        let pipeline = EventPipeline::new();
        pipeline.restart();
        assert!(session_restart_violations(&pipeline).is_empty());
    }
}

#[test]
fn the_confirmation_engine_satisfies_every_confirm_case() {
    use tessera_backend::timing::BackendTimings;
    use tessera_backend_test_support::contract::confirm_violations;
    assert_eq!(
        confirm_violations(
            &tessera_backend_test_support::FakeClock::new(),
            BackendTimings::DEFAULT
        ),
        Vec::<String>::new()
    );
}
