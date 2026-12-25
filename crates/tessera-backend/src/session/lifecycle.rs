// SPDX-License-Identifier: GPL-3.0-or-later
//! The selected session and its observation lifecycle: the tick, the failures it reports
//! and the driver of an unreachable backend.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::operation::Clock;

use tessera_core::WorkspaceId;
use tessera_core::backoff::{Backoff, BackoffPolicy};
use tessera_core::layout::WindowId;

use super::{SessionDriver, for_each_facet, session_accessors};
use crate::capabilities::{BackendOperation, CapabilityReport, OperationSet};
use crate::error::{BackendError, unsupported};
use crate::events::BackendEvent;
use crate::facets::{
    ApplicationName, DecorationFacet, GeometryRequest, GeometrySubmit, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, OutputEnumeration, OutputGeometry, OutputId, PickerFacet,
    PointerPosition, Snapshot, WindowAbove, WindowBackground, WindowFocusRead, WindowFocusRequest,
    WindowFullscreen, WindowMaximize, WindowMinimize, WindowSizeLimitsRead, WindowSticky,
    WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use crate::inspection::InspectionFacet;
use crate::registry::{BackendSlug, Probe};

#[derive(Clone, Debug)]
pub struct BackendTick {
    pub events: Vec<BackendEvent>,
    /// `None` when the inventory read failed; `failures` then says why.
    pub snapshot: Option<Snapshot>,
    /// The system has no inventory now, for example because every display sleeps. `false` with no
    /// snapshot and no failure means that the inventory is not read yet.
    pub no_inventory: bool,
    pub failures: Vec<ObservationFailure>,
}

impl BackendTick {
    /// A tick of `events` and the inventory `read`: a failed read becomes a
    /// [`ObservationStage::Snapshot`] failure with no snapshot. No inventory at all
    /// ([`BackendError::NoInventory`], e.g. every display asleep) is a state to wait out until
    /// the outputs change, not a failure: the tick carries its events, no snapshot, no failure.
    #[must_use]
    pub fn from_read(events: Vec<BackendEvent>, read: Result<Snapshot, BackendError>) -> Self {
        match read {
            Ok(snapshot) => Self {
                events,
                snapshot: Some(snapshot),
                no_inventory: false,
                failures: Vec::new(),
            },
            Err(BackendError::NoInventory) => Self {
                events,
                snapshot: None,
                no_inventory: true,
                failures: Vec::new(),
            },
            Err(error) => Self {
                events,
                snapshot: None,
                no_inventory: false,
                failures: vec![ObservationFailure {
                    stage: ObservationStage::Snapshot,
                    detail: error.to_string(),
                }],
            },
        }
    }
}

/// The observation step a failure belongs to.
///
/// Pattern: none; a closed set of steps matched exhaustively, with no
/// behaviour that varies per step.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, strum::VariantArray)]
pub enum ObservationStage {
    /// The inventory read of a tick.
    Snapshot,
    /// The whole event drain.
    EventDrain,
    /// The workspace count, names or current workspace.
    WorkspaceData,
    /// The active window.
    ActiveWindow,
    /// The lock-modifier masks a shortcut chord is normalized with.
    LockModifierMasks,
    /// The classification metadata of a window.
    WindowMetadata,
    /// The window list of every other app could not be read while the session may read: the
    /// inventory is empty because nothing could be listed, not because nothing is open.
    WindowList,
    /// The AX read of one window kept failing past the hold limit: the window is released and
    /// judged on its last known state. The detail names the window.
    WindowRead,
    /// The work area of an output.
    WorkArea,
    /// The read-back of outstanding geometry requests.
    Settle,
    /// The integration (script or extension) the backend drives is gone and being redialed:
    /// the session is suspended, not failed, so it never counts toward the failure streak.
    Integration,
}
impl ObservationStage {
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;
}

/// One observation step that failed while the observation went on.
///
/// The step's fallback stays in place: the failure is reported, not
/// repaired.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ObservationFailure {
    pub stage: ObservationStage,
    /// The underlying error, for diagnostics; never localized prose.
    pub detail: String,
}

/// The selected session: inventory, events, and the facets it really has.
pub struct BackendSession {
    id: BackendSlug,
    support_tier: crate::registry::SupportTier,
    primary_identity_field: tessera_core::IdentityField,
    permission_status: crate::registry::PermissionStatus,
    withholds_window_mutations: bool,
    system_settings_uri: Option<&'static str>,
    /// The report of the facets the driver serves, refreshed on every tick.
    capabilities: RefCell<CapabilityReport>,
    /// The probe's degradations, reasons and conditions the report carries.
    detail: Probe,
    driver: Box<dyn SessionDriver>,
    /// The PID supplied by the application for identifying its own top-level windows.
    own_pid: Option<u32>,
    /// Set on an unreachable session: raised by its driver once the adapter's own redial
    /// observed the component again, read (and cleared) by [`Self::take_reconnected`].
    reconnected: Option<Arc<AtomicBool>>,
    /// When [`Self::deliver_surface_presses`] last read the inventory.
    asked_at: std::cell::Cell<Option<Instant>>,
    /// The connection that carries the menu of the system is gone, so each delivery dials it.
    surface_down: std::cell::Cell<bool>,
}

/// Half the idle limit of the extension, so that a late tick still arrives in time.
const SURFACE_KEEPALIVE: std::time::Duration =
    std::time::Duration::from_secs(1).saturating_mul(crate::limits::EXTENSION_IDLE_DEADLINE_S / 2);

impl BackendSession {
    pub(crate) fn new(id: BackendSlug, probe: &Probe, driver: Box<dyn SessionDriver>) -> Self {
        Self {
            id,
            support_tier: crate::registry::SupportTier::Verified,
            primary_identity_field: tessera_core::IdentityField::WmClass,
            permission_status: crate::registry::PermissionStatus::NotRequired,
            withholds_window_mutations: false,
            system_settings_uri: None,
            capabilities: RefCell::new(CapabilityReport::from_session(driver.as_ref(), probe)),
            detail: probe.clone(),
            driver,
            own_pid: None,
            reconnected: None,
            asked_at: std::cell::Cell::new(None),
            surface_down: std::cell::Cell::new(false),
        }
    }

    pub(crate) const fn with_metadata(
        mut self,
        support_tier: crate::registry::SupportTier,
        primary_identity_field: tessera_core::IdentityField,
    ) -> Self {
        self.support_tier = support_tier;
        self.primary_identity_field = primary_identity_field;
        self
    }
    pub(crate) const fn with_own_pid(mut self, own_pid: Option<u32>) -> Self {
        self.own_pid = own_pid;
        self
    }

    pub(crate) const fn with_permission(
        mut self,
        permission_status: crate::registry::PermissionStatus,
        withholds_window_mutations: bool,
        system_settings_uri: Option<&'static str>,
    ) -> Self {
        self.permission_status = permission_status;
        self.withholds_window_mutations = withholds_window_mutations;
        self.system_settings_uri = system_settings_uri;
        self
    }

    /// Live permission state reported by this session's factory or permission gate.
    #[must_use]
    pub const fn permission_status(&self) -> crate::registry::PermissionStatus {
        self.permission_status
    }

    /// Whether missing permission currently withholds window-mutating operations.
    #[must_use]
    pub const fn withholds_window_mutations(&self) -> bool {
        self.withholds_window_mutations
    }

    /// Optional deep-link URI to the system settings pane where the user grants permission.
    #[must_use]
    pub const fn system_settings_uri(&self) -> Option<&'static str> {
        self.system_settings_uri
    }

    /// Support tier declared by this session's factory.
    #[must_use]
    pub const fn support_tier(&self) -> crate::registry::SupportTier {
        self.support_tier
    }

    /// Native application identifier field carried by `WindowIdentity::class`.
    #[must_use]
    pub const fn primary_identity_field(&self) -> tessera_core::IdentityField {
        self.primary_identity_field
    }

    /// Resolves the executable name for process `pid` when the backend provides the facet.
    #[must_use]
    pub fn executable_name(&self, pid: u32) -> Option<String> {
        self.driver
            .application_name_provider()?
            .executable_name(pid)
    }

    /// A session for a backend whose compositor-side component cannot be reached: it
    /// observes nothing, claims no operation and acts on nothing. Preferences open on it so
    /// the reader can install the component; it never tiles.
    ///
    /// `observer` is the adapter's read-only inspection session, when it has one: its ticks
    /// keep redialing the component, but nothing it reports (events, snapshot, facets) is
    /// passed on. Only the fact that it observed the component again is, through
    /// [`Self::take_reconnected`]; the caller then selects the backend the normal way, which
    /// is what validates it.
    pub(crate) fn unreachable(
        id: BackendSlug,
        observer: Option<Box<dyn SessionDriver>>,
        reselect_after: std::time::Duration,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let reconnected = Arc::new(AtomicBool::new(false));
        let mut session = Self::new(
            id,
            &Probe::available(OperationSet::empty()),
            Box::new(UnreachableDriver {
                observer,
                reconnected: Arc::clone(&reconnected),
                backoff: std::sync::Mutex::new(Backoff::with_policy(BackoffPolicy::fixed(
                    reselect_after,
                ))),
                clock,
            }),
        );
        session.reconnected = Some(reconnected);
        session
    }

    /// Whether an unreachable session's observer saw the component again since the last
    /// call. Always false on a session that is not unreachable. It proves nothing about the
    /// component's integrity or operations: the normal selection decides that.
    pub fn take_reconnected(&self) -> bool {
        self.reconnected
            .as_ref()
            .is_some_and(|flag| flag.swap(false, Ordering::AcqRel))
    }

    /// Whether the session waits for a compositor-side component and so serves no operation yet.
    pub fn awaits_component(&self) -> bool {
        self.reconnected.is_some()
    }

    pub fn id(&self) -> BackendSlug {
        self.id
    }

    /// Capabilities of the facets the session serves, as of the last tick.
    pub fn capabilities(&self) -> CapabilityReport {
        self.capabilities.borrow().clone()
    }

    pub fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.driver.snapshot()
    }

    /// See [`SessionDriver::snapshot_reusing_inventory`].
    pub fn snapshot_reusing_inventory(&self) -> Result<Snapshot, BackendError> {
        self.driver.snapshot_reusing_inventory()
    }

    pub fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.driver.events()
    }

    /// See [`SessionDriver::tick`]. A tick after which the session serves other operations
    /// carries [`BackendEvent::CapabilitiesChanged`].
    pub fn tick(&self) -> Result<BackendTick, BackendError> {
        self.driver
            .tick()
            .map(|tick| self.refresh_capabilities(tick))
    }

    /// See [`SessionDriver::tick_fresh`].
    pub fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        self.driver
            .tick_fresh()
            .map(|tick| self.refresh_capabilities(tick))
    }

    fn refresh_capabilities(&self, mut tick: BackendTick) -> BackendTick {
        let report = CapabilityReport::from_session(self.driver.as_ref(), &self.detail);
        let mut current = self.capabilities.borrow_mut();
        if *current != report {
            *current = report;
            tick.events.push(BackendEvent::CapabilitiesChanged);
        }
        tick
    }

    /// Resolves an app name through the selected backend's native provider.
    pub fn application_name(&self, pid: Option<u32>, app_id: &str) -> Option<String> {
        self.driver
            .application_name_provider()?
            .application_name(pid, app_id)
    }

    pub fn window_metadata(
        &self,
        window: WindowId,
    ) -> Result<Option<crate::WindowMetadata>, BackendError> {
        self.driver.window_metadata(window, self.own_pid)
    }

    /// The output that drives the display built into the machine, when the
    /// adapter can tell one.
    ///
    /// `None` means no adapter identified a built-in display, so nothing
    /// depends on the distinction.
    pub fn builtin_output(&self) -> Option<OutputId> {
        self.driver.builtin_output()
    }

    /// See [`SessionDriver::output_handle`]; an output of an adapter that gives none has the one
    /// of [`OutputHandle::of`](crate::OutputHandle::of).
    pub fn output_handle(&self, output: &crate::OutputInfo) -> crate::OutputHandle {
        self.driver
            .output_handle(output.output)
            .unwrap_or_else(|| crate::OutputHandle::of(output))
    }

    /// See [`SessionDriver::restore_workspace_ids`].
    pub fn restore_workspace_ids(
        &self,
        known: &BTreeMap<String, WorkspaceId>,
        next: WorkspaceId,
    ) -> bool {
        self.driver.restore_workspace_ids(known, next)
    }

    /// The coordinate space this session's adapter declared.
    pub fn screen_space(&self) -> crate::facets::ScreenSpace {
        self.driver.screen_space()
    }

    /// The adapter's nearest deadline, when it has one.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.driver.next_deadline()
    }

    /// What a caller that gave up on the windows still sleeps on: the connection, when the
    /// presses of a menu of the system arrive over it, and otherwise nothing.
    #[cfg(any(unix, windows))]
    pub fn surface_wake_fd(&self) -> Option<super::WakeDescriptor<'_>> {
        self.driver
            .carries_surface_presses()
            .then(|| self.driver.wake_fd())
            .flatten()
    }

    /// The only read a caller that gave up on the windows makes: each press reaches its
    /// receiver, and what the connection says about windows is dropped. Now and then the read
    /// is a request, because the extension drops a controller that only listens. A connection
    /// that is gone is dialed again, at the pace of the adapter.
    ///
    /// Answers whether the connection came back: what it showed has to be drawn again.
    #[must_use]
    pub fn deliver_surface_presses(&self) -> bool {
        if !self.driver.carries_surface_presses() {
            return false;
        }
        let now = self.driver.trace_clock().now();
        let due = self.surface_down.get()
            || self
                .asked_at
                .get()
                .is_none_or(|at| now.saturating_duration_since(at) >= SURFACE_KEEPALIVE);
        let lost = |events: &[BackendEvent]| {
            events
                .iter()
                .any(|event| matches!(event, BackendEvent::SessionInvalidated { .. }))
        };
        if !due && self.driver.events().is_ok_and(|events| !lost(&events)) {
            return false;
        }
        self.asked_at.set(Some(now));
        let tick = self.driver.tick_fresh();
        let down = tick
            .as_ref()
            .map_or(true, |tick| tick.snapshot.is_none() && !tick.no_inventory);
        let was_down = self.surface_down.replace(down);
        !down && (was_down || !due || tick.is_ok_and(|tick| lost(&tick.events)))
    }

    /// When a connection that is gone may be dialed again, for a caller that gave up on the
    /// windows and still waits for the presses of the menu.
    pub fn surface_deadline(&self) -> Option<Instant> {
        self.driver
            .carries_surface_presses()
            .then(|| self.driver.next_deadline())
            .flatten()
    }

    /// The windows a pointer drag holds right now, as the adapter reports
    /// them.
    pub fn held_windows(&self) -> HashSet<WindowId> {
        self.driver.held_windows()
    }

    /// Whether a window the session never listed is closed, not only out of sight.
    pub fn lists_every_window(&self) -> bool {
        self.driver.lists_every_window()
    }

    /// Whether the adapter can distinguish a mouse resize from other frame changes.
    pub fn reports_mouse_resize(&self) -> bool {
        self.driver.reports_mouse_resize()
    }

    /// Whether the system tiles a window by itself after a drag, so the
    /// caller holds a drop while the system places the window.
    pub fn native_drag_tiling(&self) -> bool {
        self.driver.native_drag_tiling()
    }
    /// The backend's application-name and executable-name lookup, if available.
    pub fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        self.driver.application_name_provider()
    }

    for_each_facet!(session_accessors);

    pub fn driver(&self) -> &dyn SessionDriver {
        self.driver.as_ref()
    }
}

/// The driver of a session whose backend cannot be reached: an empty inventory, no events
/// and no facet, so no operation can report a success it did not have. The observer only
/// keeps the adapter redialing; what it reads is dropped.
struct UnreachableDriver {
    observer: Option<Box<dyn SessionDriver>>,
    reconnected: Arc<AtomicBool>,
    /// Failed reselections retry after the configured fixed cooldown.
    backoff: std::sync::Mutex<Backoff>,
    clock: Arc<dyn Clock>,
}

impl SessionDriver for UnreachableDriver {
    // Keep the observer's event loop alive without exposing any of its operations.
    #[cfg(any(unix, windows))]
    fn wake_fd(&self) -> Option<super::WakeDescriptor<'_>> {
        self.observer.as_deref()?.wake_fd()
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.observer.as_deref()?.next_deadline()
    }

    /// Raises the signal once per connection and again every [`tessera_core::ops::RESELECT_AFTER`] while the
    /// connection holds: a connected observer yields a snapshot on every tick, and a signal
    /// per tick would make the caller probe and warn for a refusal that did not change.
    fn tick(&self) -> Result<BackendTick, BackendError> {
        if let Some(observer) = &self.observer {
            let connected = observer.tick().is_ok_and(|tick| tick.snapshot.is_some());
            let mut backoff = self
                .backoff
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !connected {
                backoff.record_success();
            } else {
                let now = self.clock.now();
                if backoff.admit(now) {
                    backoff.record_failure(now);
                    self.reconnected.store(true, Ordering::Release);
                }
            }
        }
        Ok(BackendTick {
            events: Vec::new(),
            snapshot: None,
            no_inventory: false,
            failures: Vec::new(),
        })
    }

    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        self.tick()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::NoInventory)
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn screen_space(&self) -> crate::facets::ScreenSpace {
        crate::facets::ScreenSpace::Root
    }

    fn session_operations(&self) -> OperationSet {
        OperationSet::empty()
    }

    fn observable_facts(&self) -> crate::capabilities::WindowFactSet {
        crate::capabilities::WindowFactSet::empty()
    }
}

impl fmt::Debug for BackendSession {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackendSession")
            .field("id", &self.id)
            .field("capabilities", &*self.capabilities.borrow())
            .finish_non_exhaustive()
    }
}
