// SPDX-License-Identifier: GPL-3.0-or-later
//! The semantic contract cases of the inspection, decorations and picker
//! facets, and the session-wide rules of `wake_fd` and `next_deadline`.
//!
//! `ReferenceSession` is a faithful in-memory session: it must produce no
//! violation. Every entry of `FAULTS` is a partial or lying implementation,
//! one rule broken, that the contract must name with that rule's tag, and
//! with no tag of another facet. `backend_registry.rs` does the same for the
//! geometry, focus, workspace, outputs and shortcut cases.

use std::cell::{Cell, RefCell};
#[cfg(unix)]
use std::os::fd::{AsFd, BorrowedFd};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use tessera_backend::inspection::{
    AppDebugInfo, EnvironmentDebugInfo, InspectionFacet, REDACTED_TITLE, WindowDebugInfo,
};
use tessera_backend::operation::Clock;
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, CapabilityReport, DecorationFacet,
    DecorationOutcome, DecorationRefusal, Decorations, DiagnosticCode, FrameExtents,
    OperationResult, OperationSet, PickerFacet, SessionDriver, Snapshot, WindowId, WindowInfo,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_backend_test_support::FakeClock;
#[cfg(unix)]
use tessera_backend_test_support::contract::Timeline;
use tessera_backend_test_support::contract::{self, ContractFixture, ContractSubject, NativeFacts};
use tessera_core::WorkspaceId;
use tessera_core::rules::{UnmanagedReason, WindowRuleSet};

use tessera_backend_test_support::contract::fakes::{rect, required_operations};

const WINDOW: WindowId = WindowId::new(0x4a0_0001);
/// A client-side-decorated window: its decorations are always refused.
const REFUSED: WindowId = WindowId::new(0x4a0_0002);
/// A dock: listed by the full dump, left out of the managed one.
const DOCK: WindowId = WindowId::new(0x4a0_0003);
/// A window the dump claims and the inventory never lists.
const DIVERGENT: WindowId = WindowId::new(0x4a0_0009);
const GONE: WindowId = WindowId::new(0xdead);
const DECORATED: FrameExtents = FrameExtents::new(2, 2, 24, 2);
const PICK_TIMEOUT: Duration = Duration::from_millis(60);

/// One rule broken on purpose.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    None,
    InspectionWindowMissing,
    InspectionGoneWindowListed,
    InspectionDuplicate,
    InspectionManagedWithReason,
    InspectionTitleNotRedacted,
    InspectionUnmanagedListed,
    InspectionAppsMismatch,
    InspectionNoDesktop,
    /// The dump lists a managed window the inventory does not have.
    InspectionDivergesFromInventory,
    DecorationsHideNoOp,
    /// The inventory reports no extents, so no hide or restore can be seen in it.
    DecorationsExtentsUnreported,
    DecorationsSecondHideLosesOriginal,
    DecorationsRestoreToDefault,
    DecorationsGoneWindowAccepted,
    DecorationsGoneWindowUnsupported,
    DecorationsRefusalSilent,
    DecorationsRefusedWindowChanged,
    DecorationsRestoreAllShort,
    PickerRefusalUnsupported,
    PickerEventAfterRefusal,
    PickerSecondBeginFails,
    PickerCancelSilent,
    PickerCancelTwice,
    /// A pick that is cancelled while the caller has no way to learn of it:
    /// only a session with a wake-up descriptor can hide it.
    #[cfg(unix)]
    PickerCancelWithoutWakeup,
    PickerIdleCancelReported,
    PickerNeverTimesOut,
    /// A session that names a different descriptor on every call.
    #[cfg(unix)]
    SessionWakeFdUnstable,
    /// A session that queues an event and neither makes the descriptor
    /// readable nor sets a deadline.
    #[cfg(unix)]
    SessionEventWithoutWake,
}

/// Each fault with the rule that must catch it.
const FAULTS: &[(Fault, &str)] = &[
    (Fault::InspectionWindowMissing, "inspection.window-missing"),
    (
        Fault::InspectionDivergesFromInventory,
        "inspection.managed-window-not-in-inventory",
    ),
    (
        Fault::InspectionGoneWindowListed,
        "inspection.gone-window-listed",
    ),
    (Fault::InspectionDuplicate, "inspection.duplicate-windows"),
    (
        Fault::InspectionManagedWithReason,
        "inspection.managed-reason-mismatch",
    ),
    (
        Fault::InspectionTitleNotRedacted,
        "inspection.title-not-redacted",
    ),
    (
        Fault::InspectionUnmanagedListed,
        "inspection.unmanaged-listed",
    ),
    (Fault::InspectionAppsMismatch, "inspection.apps-mismatch"),
    (
        Fault::InspectionNoDesktop,
        "inspection.environment-desktops",
    ),
    (Fault::DecorationsHideNoOp, "decorations.hide-not-observed"),
    (
        Fault::DecorationsExtentsUnreported,
        "decorations.not-observed",
    ),
    (
        Fault::DecorationsSecondHideLosesOriginal,
        "decorations.original-not-restored",
    ),
    (
        Fault::DecorationsRestoreToDefault,
        "decorations.original-not-restored",
    ),
    (
        Fault::DecorationsGoneWindowAccepted,
        "decorations.gone-window-accepted",
    ),
    (
        Fault::DecorationsGoneWindowUnsupported,
        "decorations.failure-reported-as-unsupported",
    ),
    (
        Fault::DecorationsRefusalSilent,
        "decorations.refusal-unreported",
    ),
    (
        Fault::DecorationsRefusedWindowChanged,
        "decorations.refused-window-changed",
    ),
    (
        Fault::DecorationsRestoreAllShort,
        "decorations.restore-all-length",
    ),
    (
        Fault::PickerRefusalUnsupported,
        "picker.refusal-reported-as-unsupported",
    ),
    (Fault::PickerEventAfterRefusal, "picker.event-after-refusal"),
    (Fault::PickerSecondBeginFails, "picker.second-begin-failed"),
    (Fault::PickerCancelSilent, "picker.cancel-not-reported-once"),
    (Fault::PickerCancelTwice, "picker.cancel-not-reported-once"),
    (
        Fault::PickerIdleCancelReported,
        "picker.idle-cancel-reported",
    ),
    (
        Fault::PickerNeverTimesOut,
        "picker.timeout-not-reported-once",
    ),
];

/// Every fault, with the rule that must catch it.
///
/// The faults that need a wake-up descriptor join the table only where a
/// session has one: without a descriptor the caller polls at a fixed rate and
/// never misses pending work.
fn faults() -> impl Iterator<Item = (Fault, &'static str)> {
    #[cfg(unix)]
    {
        FAULTS.iter().copied().chain([
            (
                Fault::PickerCancelWithoutWakeup,
                "picker.cancel-without-wakeup",
            ),
            (Fault::SessionWakeFdUnstable, "session.wake-fd-unstable"),
        ])
    }
    #[cfg(not(unix))]
    {
        FAULTS.iter().copied()
    }
}

/// A session with three windows, its decorations, a pick, and a wake-up
/// descriptor, with one optional fault.
///
/// Pattern: none; a test double that keeps only the state the cases read.
struct ReferenceSession {
    fault: Fault,
    /// The windows Tessera hid, with the extents each had before.
    saved: RefCell<Vec<(WindowId, FrameExtents)>>,
    extents: RefCell<Vec<(WindowId, FrameExtents)>>,
    /// The deadline of the running pick.
    pick: Cell<Option<Instant>>,
    /// The time the session runs on, and the contract waits on.
    clock: FakeClock,
    staged: RefCell<Vec<BackendEvent>>,
    /// The wake-up descriptor, which only a Unix session has.
    #[cfg(unix)]
    wake: (UnixStream, UnixStream),
    /// Which end `wake_fd` named last, for the unstable fault.
    #[cfg(unix)]
    flip: Cell<bool>,
}

impl ReferenceSession {
    fn new(fault: Fault) -> Self {
        Self {
            fault,
            saved: RefCell::new(Vec::new()),
            extents: RefCell::new(vec![
                (WINDOW, DECORATED),
                (REFUSED, FrameExtents::default()),
                (DOCK, FrameExtents::default()),
            ]),
            pick: Cell::new(None),
            clock: FakeClock::new(),
            staged: RefCell::new(Vec::new()),
            #[cfg(unix)]
            wake: UnixStream::pair().expect("socket pair"),
            #[cfg(unix)]
            flip: Cell::new(false),
        }
    }

    fn is(&self, fault: Fault) -> bool {
        self.fault == fault
    }

    fn extents_of(&self, window: WindowId) -> Option<FrameExtents> {
        self.extents
            .borrow()
            .iter()
            .find(|(known, _)| *known == window)
            .map(|(_, extents)| *extents)
    }

    fn set_extents(&self, window: WindowId, value: FrameExtents) {
        if let Some(entry) = self
            .extents
            .borrow_mut()
            .iter_mut()
            .find(|(known, _)| *known == window)
        {
            entry.1 = value;
        }
    }

    fn debug_window(&self, window: WindowId, managed: bool) -> WindowDebugInfo {
        WindowDebugInfo {
            id: window.raw(),
            title: format!("title {}", window.raw()),
            app_name: "Fixture".to_owned(),
            application_instance: "fixture".to_owned(),
            frame: rect(0, 0, 100, 100),
            frame_extents: None,
            is_managed: managed,
            unmanaged_reason: (!managed).then_some(UnmanagedReason::NonTileableType),
            placement: tessera_core::rules::WindowPlacementClass::Tiled,
            fullscreen: tessera_core::observed::Observed::Known(false),
            pid: None,
        }
    }

    fn end_pick(&self) {
        if self.pick.take().is_some() {
            self.staged.borrow_mut().push(BackendEvent::PickCancelled);
        }
    }
}

impl SessionDriver for ReferenceSession {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        let windows = self
            .extents
            .borrow()
            .iter()
            // The inventory lists the managed population; a dock stays in the dump only.
            .filter(|(window, _)| *window != DOCK)
            .map(|(window, extents)| WindowInfo {
                window: *window,
                frame: rect(0, 0, 100, 100),
                client: rect(0, 0, 100, 100),
                extents: (!self.is(Fault::DecorationsExtentsUnreported)).then_some(*extents),
                state: tessera_backend_test_support::ordinary(),
                membership: WorkspaceId::new(0).into(),
                output: None,
            })
            .collect();
        Ok(Snapshot {
            screen: rect(0, 0, 1920, 1080),
            active_window: Some(WINDOW),
            windows,
            workspace: WorkspaceId::new(0),
            workspaces: vec![WorkspaceId::new(0)],
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec![String::new()],
            workspace_keys: Vec::new(),
            outputs: Vec::new(),
        })
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let expired = self
            .pick
            .get()
            .is_some_and(|deadline| self.clock.now() >= deadline);
        if expired && !self.is(Fault::PickerNeverTimesOut) {
            self.end_pick();
        }
        Ok(std::mem::take(&mut *self.staged.borrow_mut()))
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        let flip = self.is(Fault::SessionWakeFdUnstable) && self.flip.replace(!self.flip.get());
        Some(if flip {
            self.wake.1.as_fd()
        } else {
            self.wake.0.as_fd()
        })
    }

    /// Staged events are due now: nothing writes the descriptor for them.
    fn next_deadline(&self) -> Option<Instant> {
        #[cfg(unix)]
        if self.is(Fault::PickerCancelWithoutWakeup) || self.is(Fault::SessionEventWithoutWake) {
            return None;
        }
        let staged = (!self.staged.borrow().is_empty()).then(|| self.clock.now());
        [staged, self.pick.get()].into_iter().flatten().min()
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        Some(self)
    }

    fn decorations(&self) -> Option<&dyn DecorationFacet> {
        Some(self)
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        Some(self)
    }
}

impl InspectionFacet for ReferenceSession {
    fn windows(
        &self,
        request: InspectionRequest,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        let mut windows = vec![self.debug_window(REFUSED, true)];
        if !self.is(Fault::InspectionWindowMissing) {
            windows.insert(0, self.debug_window(WINDOW, true));
        }
        if request.scope.includes_unmanaged() || self.is(Fault::InspectionUnmanagedListed) {
            windows.push(self.debug_window(DOCK, false));
        }
        if self.is(Fault::InspectionGoneWindowListed) {
            windows.push(self.debug_window(GONE, true));
        }
        if self.is(Fault::InspectionDivergesFromInventory) {
            windows.push(self.debug_window(DIVERGENT, true));
        }
        if self.is(Fault::InspectionDuplicate) {
            windows.push(self.debug_window(REFUSED, true));
        }
        if self.is(Fault::InspectionManagedWithReason) {
            windows[0].unmanaged_reason = Some(UnmanagedReason::Modal);
        }
        for window in &mut windows {
            window.apply_redaction(
                request.titles.is_redacted() && !self.is(Fault::InspectionTitleNotRedacted),
            );
        }
        Ok(windows)
    }

    fn apps(
        &self,
        scope: InspectionScope,
        rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        let mut windows: Vec<u64> = self
            .windows(
                InspectionRequest {
                    scope,
                    titles: TitleVisibility::Visible,
                },
                rules,
            )?
            .iter()
            .map(|window| window.id)
            .collect();
        if self.is(Fault::InspectionAppsMismatch) {
            windows.pop();
        }
        Ok(vec![AppDebugInfo {
            id: "fixture".to_owned(),
            name: "Fixture".to_owned(),
            window_count: windows.len(),
            windows,
        }])
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Ok(EnvironmentDebugInfo {
            window_manager: Some("reference".to_owned()),
            current_desktop: Some(if self.is(Fault::InspectionNoDesktop) {
                1
            } else {
                0
            }),
            desktop_count: 1,
            desktop_names: vec![String::new()],
            details: Vec::new(),
            active_window: Some(0x4a0_0001),
            monitors: Vec::new(),
        })
    }
}

impl DecorationFacet for ReferenceSession {
    fn set_decorations(
        &self,
        window: WindowId,
        decorations: Decorations,
    ) -> Result<OperationResult<DecorationOutcome>, BackendError> {
        let Some(current) = self.extents_of(window) else {
            return match self.fault {
                Fault::DecorationsGoneWindowAccepted => Ok(OperationResult::Applied {
                    observed: DecorationOutcome::Executed {
                        window,
                        decorations,
                    },
                    at: Instant::now(),
                }),
                Fault::DecorationsGoneWindowUnsupported => Ok(OperationResult::Unsupported {
                    reason: DiagnosticCode::OperationAbsent,
                }),
                _ => Err(BackendError::WindowGone { window }),
            };
        };
        if window == REFUSED {
            if self.is(Fault::DecorationsRefusedWindowChanged) {
                self.set_extents(window, DECORATED);
            }
            return if self.is(Fault::DecorationsRefusalSilent) {
                Ok(OperationResult::Applied {
                    observed: DecorationOutcome::NoOp {
                        window,
                        decorations,
                    },
                    at: Instant::now(),
                })
            } else {
                Err(BackendError::DecorationsRefused {
                    window,
                    reason: DecorationRefusal::ClientSide,
                })
            };
        }
        let mut executed = false;
        match decorations {
            Decorations::Hidden => {
                let mut saved = self.saved.borrow_mut();
                let known = saved.iter().position(|(known, _)| *known == window);
                match known {
                    Some(index) if self.is(Fault::DecorationsSecondHideLosesOriginal) => {
                        saved[index].1 = current;
                    }
                    Some(_) => {}
                    None => {
                        saved.push((window, current));
                        executed = true;
                    }
                }
                if !self.is(Fault::DecorationsHideNoOp) {
                    self.set_extents(window, FrameExtents::default());
                    executed = true;
                }
            }
            Decorations::Restored => {
                let mut saved = self.saved.borrow_mut();
                if let Some(index) = saved.iter().position(|(known, _)| *known == window) {
                    let (_, original) = saved.remove(index);
                    let restored = if self.is(Fault::DecorationsRestoreToDefault) {
                        FrameExtents::new(1, 1, 1, 1)
                    } else {
                        original
                    };
                    self.set_extents(window, restored);
                    executed = true;
                }
            }
        }
        let outcome = if executed {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        };
        Ok(OperationResult::Applied {
            observed: outcome,
            at: Instant::now(),
        })
    }

    fn restore_all(
        &self,
        windows: &[WindowId],
    ) -> Vec<Result<OperationResult<DecorationOutcome>, BackendError>> {
        let mut results: Vec<_> = windows
            .iter()
            .map(|window| self.set_decorations(*window, Decorations::Restored))
            .collect();
        if self.is(Fault::DecorationsRestoreAllShort) {
            results.pop();
        }
        results
    }
}

impl PickerFacet for ReferenceSession {
    fn begin_pick(&self) -> Result<(), BackendError> {
        if self.is(Fault::PickerRefusalUnsupported) {
            return Err(tessera_backend::unsupported_operation(
                BackendOperation::WindowPick,
                tessera_backend::UnsupportedReason::NotImplemented,
            ));
        }
        if self.is(Fault::PickerEventAfterRefusal) {
            self.staged.borrow_mut().push(BackendEvent::PickCancelled);
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowPick,
                "AlreadyGrabbed",
            ));
        }
        if self.pick.get().is_some() {
            return if self.is(Fault::PickerSecondBeginFails) {
                Err(BackendError::protocol(
                    tessera_backend::BackendOperation::WindowPick,
                    "AlreadyGrabbed",
                ))
            } else {
                Ok(())
            };
        }
        self.pick.set(Some(self.clock.now() + PICK_TIMEOUT));
        Ok(())
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        if self.pick.get().is_none() {
            if self.is(Fault::PickerIdleCancelReported) {
                self.staged.borrow_mut().push(BackendEvent::PickCancelled);
            }
            return Ok(());
        }
        if self.is(Fault::PickerCancelSilent) {
            self.pick.set(None);
            return Ok(());
        }
        self.end_pick();
        if self.is(Fault::PickerCancelTwice) {
            self.staged.borrow_mut().push(BackendEvent::PickCancelled);
        }
        Ok(())
    }
}

fn fixture() -> ContractFixture {
    ContractFixture {
        window: WINDOW,
        gone_window: GONE,
        unknown_workspace: WorkspaceId::new(99),
        unknown_output: tessera_backend::OutputId::new(99),
        occupied_chord: contract::chord("t", true, true),
        refused_window: Some(REFUSED),
        pick_timeout: Some(PICK_TIMEOUT),
        // The session declares only inspection, decorations and the picker: no observation case
        // runs on it.
        native: NativeFacts::UNREAD,
    }
}

fn declared() -> CapabilityReport {
    CapabilityReport::from_operations(OperationSet::from_slice(&[
        BackendOperation::WindowInspect,
        BackendOperation::DecorationRead,
        BackendOperation::DecorationSet,
        BackendOperation::WindowPick,
    ]))
}

fn violations(fault: Fault) -> Vec<String> {
    let session = ReferenceSession::new(fault);
    contract::violations(
        &ContractSubject::from_driver(&session).with_timeline(&session.clock),
        &declared(),
        &fixture(),
    )
}

#[test]
fn the_reference_session_satisfies_every_new_case() {
    let found = violations(Fault::None);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn every_fault_is_named_by_its_own_rule_and_no_other_facet() {
    for (fault, rule) in faults() {
        let found = violations(fault);
        assert!(
            found.iter().any(|violation| violation.starts_with(rule)),
            "{fault:?} must be reported as `{rule}`, got {found:#?}"
        );
        let facet = rule.split('.').next().expect("a facet prefix");
        assert!(
            found
                .iter()
                .all(|violation| violation.starts_with(&format!("{facet}."))),
            "{fault:?} leaked into another facet: {found:#?}"
        );
    }
}

#[test]
fn every_new_case_has_a_fault_proving_it_catches_a_lie() {
    for case in contract::CASES.iter().filter(|case| {
        matches!(
            case.operation,
            BackendOperation::WindowInspect
                | BackendOperation::DecorationRead
                | BackendOperation::DecorationSet
                | BackendOperation::WindowPick
        )
    }) {
        // The case itself must name the fault: another case of the same facet
        // catching it proves nothing about this one.
        let caught = faults().any(|(fault, rule)| {
            let session = ReferenceSession::new(fault);
            (case.check)(
                &ContractSubject::from_driver(&session).with_timeline(&session.clock),
                &fixture(),
            )
            .iter()
            .any(|violation| violation.starts_with(rule))
        });
        assert!(
            caught,
            "the {} case for {} has no fault proving it catches a lie",
            case.rule, case.operation
        );
    }
    // The session rules only exist where a session has a wake-up descriptor.
    #[cfg(unix)]
    assert!(faults().any(|(_, rule)| rule.starts_with("session.")));
}

#[test]
fn the_effect_cases_need_the_session() {
    let session = ReferenceSession::new(Fault::None);
    let without_driver = ContractSubject {
        inspection: Some(&session),
        decorations: Some(&session),
        picker: Some(&session),
        ..ContractSubject::new()
    };
    assert_eq!(
        contract::violations(&without_driver, &declared(), &fixture()),
        vec![
            "inspection.not-observed: no session to read back".to_owned(),
            "decorations.not-observed: no session to read back".to_owned(),
            "picker.no-event-stream".to_owned(),
        ]
    );
}

#[test]
fn the_redacted_title_is_the_shared_marker() {
    let session = ReferenceSession::new(Fault::None);
    let windows = session
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Redacted,
            },
            &WindowRuleSet::default(),
        )
        .expect("dump");
    assert!(windows.iter().all(|window| window.title == REDACTED_TITLE));
}

/// The trait defaults stay inside the contract: no descriptor and no
/// deadline is a session the caller polls.
#[test]
fn the_default_wake_up_passes_the_session_rules() {
    let driver = required_operations();
    #[cfg(unix)]
    assert!(driver.wake_fd().is_none());
    assert!(driver.next_deadline().is_none());
    assert!(contract::session_violations(&driver).is_empty());
}

/// The write a session performs that queues one event.
#[cfg(unix)]
fn queue_event(session: &ReferenceSession) {
    session
        .staged
        .borrow_mut()
        .push(BackendEvent::PickCancelled);
}

#[cfg(unix)]
#[test]
fn an_event_queued_without_a_wake_is_named() {
    let session = ReferenceSession::new(Fault::SessionEventWithoutWake);
    let found =
        contract::event_without_wake_violations_on(&session.clock, &session, None, &mut || {
            queue_event(&session);
        });
    assert_eq!(found, vec!["session.event-without-wake".to_owned()]);
}

#[cfg(unix)]
#[test]
fn a_queued_event_with_a_readable_descriptor_or_due_deadline_passes() {
    let faithful = ReferenceSession::new(Fault::None);
    assert!(
        contract::event_without_wake_violations_on(&faithful.clock, &faithful, None, &mut || {
            queue_event(&faithful)
        })
        .is_empty()
    );
    let lying = ReferenceSession::new(Fault::SessionEventWithoutWake);
    assert!(
        contract::event_without_wake_violations_on(
            &lying.clock,
            &lying,
            Some(|_| true),
            &mut || queue_event(&lying)
        )
        .is_empty()
    );
}

#[test]
fn a_polled_session_passes_the_event_wake_rule() {
    let driver = required_operations();
    assert!(contract::event_without_wake_violations(&driver, None, &mut || {}).is_empty());
}

/// A readiness-driven session over a real loopback socket pair: `write`
/// wakes it, or does not, and `events` consumes the wake byte like an
/// adapter's drain does.
#[cfg(unix)]
struct SocketSession {
    reference: ReferenceSession,
    wake: (std::net::TcpStream, std::net::TcpStream),
}

#[cfg(unix)]
impl SocketSession {
    fn new() -> Self {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let near =
            std::net::TcpStream::connect(listener.local_addr().expect("addr")).expect("connect");
        let (far, _) = listener.accept().expect("accept");
        near.set_nonblocking(true).expect("nonblocking");
        Self {
            reference: ReferenceSession::new(Fault::None),
            wake: (near, far),
        }
    }

    /// Makes the descriptor readable, as the adapter's background thread does.
    fn wake_writer(&self) -> std::net::TcpStream {
        self.wake.1.try_clone().expect("clone")
    }
}

#[cfg(unix)]
impl SessionDriver for SocketSession {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.reference.snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let mut byte = [0_u8; 64];
        while std::io::Read::read(&mut &self.wake.0, &mut byte).is_ok_and(|read| read > 0) {}
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }

    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        Some(self.wake.0.as_fd())
    }
}

/// The caller's poll: whether the descriptor holds an unread byte.
#[cfg(unix)]
fn holds_a_byte(descriptor: BorrowedFd<'_>) -> bool {
    let stream = std::net::TcpStream::from(descriptor.try_clone_to_owned().expect("dup"));
    stream.peek(&mut [0_u8]).is_ok_and(|read| read > 0)
}

/// Loopback delivery is asynchronous: waits until `stream` holds the byte
/// that was written to its peer.
#[cfg(unix)]
fn wait_for_byte(stream: &std::net::TcpStream) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !holds_a_byte(stream.as_fd()) {
        assert!(Instant::now() < deadline, "the wake byte never arrived");
        std::thread::yield_now();
    }
}

/// A timeline whose first step lets the delayed writer run, so the byte
/// arrives after the first check and never before it.
#[cfg(unix)]
struct ReleasesWriter {
    clock: FakeClock,
    release: std::sync::mpsc::Sender<()>,
    wake: std::net::TcpStream,
}

#[cfg(unix)]
impl Clock for ReleasesWriter {
    fn now(&self) -> Instant {
        self.clock.now()
    }
}

#[cfg(unix)]
impl Timeline for ReleasesWriter {
    fn pass(&self, step: Duration) {
        if self.release.send(()).is_ok() {
            wait_for_byte(&self.wake);
        }
        self.clock.pass(step);
    }
}

#[cfg(unix)]
#[test]
fn an_event_pushed_from_another_thread_after_a_delay_passes_the_wake_rule() {
    let session = SocketSession::new();
    let writer = session.wake_writer();
    let (release, released) = std::sync::mpsc::channel();
    let timeline = ReleasesWriter {
        clock: FakeClock::new(),
        release,
        wake: session.wake.0.try_clone().expect("clone"),
    };
    let mut released = Some(released);
    let mut pusher = None;
    let found = contract::event_without_wake_violations_on(
        &timeline,
        &session,
        Some(holds_a_byte),
        &mut || {
            let released = released.take().expect("one write");
            let mut writer = writer.try_clone().expect("clone");
            pusher = Some(std::thread::spawn(move || {
                released.recv().expect("released");
                std::io::Write::write_all(&mut writer, &[1]).expect("wake");
            }));
        },
    );
    pusher.expect("write ran").join().expect("pusher");
    assert!(found.is_empty(), "{found:?}");
}

#[cfg(unix)]
#[test]
fn a_stale_readable_wake_does_not_hide_a_write_that_never_wakes() {
    let session = SocketSession::new();
    std::io::Write::write_all(&mut session.wake_writer(), &[1]).expect("stale wake");
    wait_for_byte(&session.wake.0);
    let found = contract::event_without_wake_violations_on(
        &FakeClock::new(),
        &session,
        Some(holds_a_byte),
        &mut || {},
    );
    assert_eq!(found, vec!["session.event-without-wake".to_owned()]);
}

#[test]
fn a_run_that_waits_out_its_deadlines_takes_no_wall_time() {
    let session = ReferenceSession::new(Fault::DecorationsHideNoOp);
    let started = Instant::now();
    let virtual_start = session.clock.now();
    let found = contract::violations(
        &ContractSubject::from_driver(&session).with_timeline(&session.clock),
        &declared(),
        &fixture(),
    );
    assert!(
        found
            .iter()
            .any(|violation| violation.starts_with("decorations.hide-not-observed")),
        "{found:#?}"
    );
    // The hide never shows, so the case waits the shared settle deadline.
    assert!(session.clock.now() - virtual_start >= tessera_backend::timing::SETTLE_TIMEOUT);
    assert!(started.elapsed() < Duration::from_secs(1));
}
