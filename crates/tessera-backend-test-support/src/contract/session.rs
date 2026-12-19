// SPDX-License-Identifier: GPL-3.0-or-later
//! The session-wide rules, the shared waiting helpers and the inventory case.

use super::{ContractFixture, ContractSubject, Readiness};
use crate::FakeClock;
use std::fmt::Debug;
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::time::Duration;
#[cfg(any(unix, windows))]
use tessera_backend::WakeDescriptor;
use tessera_backend::WindowId;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::WindowInfo;
use tessera_backend::operation::{Clock, SystemClock};
use tessera_backend::registry::{BackendError, SessionDriver};
use tessera_core::ops::POLL_STEP;

/// How long an asynchronous effect (a window manager request, a protocol request) may take to become
/// observable before the contract reports it as missing.
pub(super) const SETTLE: Duration = tessera_backend::timing::SETTLE_TIMEOUT;

/// The time a contract run waits on.
///
/// A deadline is measured on the clock, and `pass` lets one polling step of
/// it go by. A real session needs real time to settle; a test double moves a
/// [`FakeClock`], so the deadline is reached without anyone waiting.
pub trait Timeline: Clock {
    /// Lets `step` go by before the next read.
    fn pass(&self, step: Duration);
}

impl Timeline for SystemClock {
    fn pass(&self, step: Duration) {
        // The effect happens in another process, so there is no event to wait on.
        std::thread::park_timeout(step);
    }
}

impl Timeline for FakeClock {
    fn pass(&self, step: Duration) {
        self.advance(step);
    }
}

/// The inventory lists the managed window at the frame the platform holds and not the vanished
/// one, and the event stream answers.
pub(super) fn inventory_case(
    subject: &ContractSubject<'_>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let Some(driver) = subject.driver else {
        return vec!["inventory.no-session".to_owned()];
    };
    let mut found = Vec::new();
    match driver.snapshot() {
        Ok(snapshot) => {
            match (snapshot.window(fixture.window), fixture.native.frame) {
                (None, _) => found.push("inventory.window-missing".to_owned()),
                (Some(_), None) => {
                    found.push("inventory.frame-not-judged: no native frame".to_owned());
                }
                (Some(info), Some(native)) if info.frame != native => found.push(format!(
                    "inventory.frame-misreported: native {native:?}, listed {:?}",
                    info.frame
                )),
                (Some(_), Some(_)) => {}
            }
            if snapshot.window(fixture.gone_window).is_some() {
                found.push("inventory.gone-window-listed".to_owned());
            }
        }
        Err(error) => found.push(format!("inventory.snapshot-failed: {error}")),
    }
    if let Err(error) = driver.events() {
        found.push(format!("inventory.events-failed: {error}"));
    }
    found
}

/// Why a contract probe could not read what it checks.
#[derive(Debug, PartialEq, thiserror::Error)]
pub(super) enum ProbeError {
    #[error("workspace.operation-missing")]
    OperationMissing,
    #[error("workspace.list-failed: {0}")]
    WorkspaceList(BackendError),
    #[error("{rule}.inventory-failed: {source}")]
    Inventory {
        rule: &'static str,
        source: BackendError,
    },
    #[error("{0}")]
    Backend(#[from] BackendError),
}

/// The session-wide rules that belong to no facet.
///
/// `SessionDriver::wake_fd` is one descriptor for the whole session: the
/// caller duplicates it once and waits on the duplicate, so a second call
/// must name the same descriptor. The default `None` passes.
pub fn session_violations(driver: &dyn SessionDriver) -> Vec<String> {
    #[cfg(any(unix, windows))]
    {
        let first = driver.wake_fd().map(descriptor_identity);
        let second = driver.wake_fd().map(descriptor_identity);
        if first == second {
            Vec::new()
        } else {
            vec![format!(
                "session.wake-fd-unstable: {first:?} then {second:?}"
            )]
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        // No session exposes a descriptor, so the rule has nothing to check.
        let _ = driver;
        Vec::new()
    }
}

/// A write that queues an event reaches a readiness-driven caller.
///
/// The queue is drained first, so stale readiness cannot vouch for the
/// write. `write` performs one operation that queues an event; before the
/// event is drained, the descriptor is readable or the deadline is due
/// (`session.event-without-wake`). An adapter that pushes from another
/// thread has `SETTLE` to do so. A session without a descriptor is polled
/// and passes. The caller drains the queued event afterwards.
pub fn event_without_wake_violations(
    driver: &dyn SessionDriver,
    readiness: Option<Readiness>,
    write: &mut dyn FnMut(),
) -> Vec<String> {
    event_without_wake_violations_on(&SystemClock, driver, readiness, write)
}

/// [`event_without_wake_violations`], waiting on `timeline`.
pub fn event_without_wake_violations_on(
    timeline: &dyn Timeline,
    driver: &dyn SessionDriver,
    readiness: Option<Readiness>,
    write: &mut dyn FnMut(),
) -> Vec<String> {
    if let Err(error) = driver.events() {
        return vec![format!("session.drain-failed: {error}")];
    }
    write();
    let deadline = timeline.now() + SETTLE;
    loop {
        if wakes_for_pending_work(timeline, driver, readiness) {
            return Vec::new();
        }
        if timeline.now() >= deadline {
            return vec!["session.event-without-wake".to_owned()];
        }
        timeline.pass(POLL_STEP);
    }
}

/// The OS identity of a wake descriptor: the raw fd, or the raw handle value.
#[cfg(unix)]
fn descriptor_identity(descriptor: WakeDescriptor<'_>) -> i64 {
    i64::from(descriptor.as_raw_fd())
}

/// The OS identity of a wake descriptor: the raw fd, or the raw handle value.
#[cfg(windows)]
fn descriptor_identity(descriptor: WakeDescriptor<'_>) -> usize {
    descriptor.identity()
}

/// Whether the caller of a readiness-driven loop would learn of pending
/// work: the descriptor is readable, or the deadline is due.
///
/// A session without a descriptor is polled at a fixed rate, so it is never
/// blind to pending work.
pub(super) fn wakes_for_pending_work(
    timeline: &dyn Timeline,
    driver: &dyn SessionDriver,
    readiness: Option<Readiness>,
) -> bool {
    #[cfg(any(unix, windows))]
    {
        let Some(fd) = driver.wake_fd() else {
            return true;
        };
        readiness.is_some_and(|readable| readable(fd))
            || driver
                .next_deadline()
                .is_some_and(|deadline| deadline <= timeline.now())
    }
    #[cfg(not(any(unix, windows)))]
    {
        // Without a descriptor the caller polls at a fixed rate, so it is
        // never blind to pending work.
        let _ = (timeline, driver, readiness);
        true
    }
}

/// Operations the driver hands out, through its accessors and through the
/// session contract itself.
pub fn exposed_operations(driver: &dyn SessionDriver) -> OperationSet {
    let subject = ContractSubject::from_driver(driver);
    let mut exposed = subject.session_operations;
    for operation in BackendOperation::ALL {
        if subject.implements(operation) {
            exposed = exposed.with(operation);
        }
    }
    exposed
}

/// Every operation on which a declaration and a driver disagree.
///
/// `<operation>.declared-not-exposed` is a claim the driver cannot honour (the
/// session would refuse an operation its report calls supported);
/// `<operation>.exposed-not-declared` is an operation the session hands out
/// while its report calls it unsupported. Both make the capability report lie,
/// so a test double and an adapter alike must declare exactly what they expose.
pub fn declaration_mismatches(declared: OperationSet, driver: &dyn SessionDriver) -> Vec<String> {
    let exposed = exposed_operations(driver);
    BackendOperation::ALL
        .into_iter()
        .filter_map(
            |operation| match (declared.contains(operation), exposed.contains(operation)) {
                (true, false) => Some(format!("{}.declared-not-exposed", operation.as_str())),
                (false, true) => Some(format!("{}.exposed-not-declared", operation.as_str())),
                _ => None,
            },
        )
        .collect()
}

/// Probes `factory`, opens what the probe accepted, and compares the
/// declared operations with the ones the opened driver exposes.
pub fn factory_declaration_mismatches(
    factory: &dyn tessera_backend::registry::BackendFactory,
) -> Result<Vec<String>, BackendError> {
    let probe = factory.probe();
    let driver = factory.open(&probe)?;
    Ok(declaration_mismatches(probe.operations(), driver.as_ref()))
}

/// Reads until `done` accepts the value or `patience` runs out on `timeline`,
/// letting `step` pass between reads; the last value read is returned either
/// way.
pub(super) fn poll<T, E>(
    timeline: &dyn Timeline,
    patience: Duration,
    step: Duration,
    mut read: impl FnMut() -> Result<T, E>,
    done: impl Fn(&T) -> bool,
) -> Result<T, E> {
    let deadline = timeline.now() + patience;
    loop {
        let value = read()?;
        if done(&value) || timeline.now() >= deadline {
            return Ok(value);
        }
        timeline.pass(step);
    }
}

pub(super) fn settle(timeline: &dyn Timeline, mut observed: impl FnMut() -> bool) -> bool {
    poll(
        timeline,
        SETTLE,
        POLL_STEP,
        || Ok::<_, std::convert::Infallible>(observed()),
        |observed| *observed,
    )
    .unwrap_or(false)
}

/// The inventory entry of `window` once it satisfies `wanted`, or the last one
/// read when it never does. The events the change produced are drained first,
/// as a caller does between two inventories.
pub(super) fn settled_window(
    timeline: &dyn Timeline,
    driver: &dyn SessionDriver,
    window: WindowId,
    rule: &'static str,
    wanted: impl Fn(&WindowInfo) -> bool,
) -> Result<Option<WindowInfo>, ProbeError> {
    poll(
        timeline,
        SETTLE,
        POLL_STEP,
        || {
            let _ = driver.events();
            driver
                .snapshot()
                .map_err(|source| ProbeError::Inventory { rule, source })
                .map(|snapshot| snapshot.window(window).cloned())
        },
        |info| info.as_ref().is_some_and(&wanted),
    )
}
