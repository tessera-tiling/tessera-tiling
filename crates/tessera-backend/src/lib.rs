// SPDX-License-Identifier: GPL-3.0-or-later
//! Backend contract between the tiling core and window-manager adapters.
//!
//! The registry is compiled in: no dynamic plugin loading and no capability claim without a facet.
//!
//! Boundary rules enforced by this crate:
//!
//! * It does not know which adapters exist: the composition root owns the list of
//!   backends and identifies each by an opaque [`BackendSlug`].
//! * No platform protocol type appears here; adapters translate.
//! * Reported capabilities derive from implemented facets only.
//! * Every unavailable operation returns a typed error, never a silent no-op.
//! * Workspace and output identities stay opaque: a session may expose one global
//!   workspace list that is never split per output.
//! * Nothing assumes one platform's way of doing things. `WindowInfo::extents` is
//!   `None` when the frame around a client is unknown (zero is a known answer), a drop
//!   is a [`DropTarget`] (a position, a window or unknown) instead of a global
//!   pointer, and each session declares the [`ScreenSpace`] of every coordinate
//!   it reports through `SessionDriver::screen_space`.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]

pub mod capabilities;
mod monitor_identity;
pub use monitor_identity::PRIMARY_OUTPUT_SCRIPT;
pub use monitor_identity::{
    EdidIdentity, OutputHandle, Redacted, TESSERA_COMPUTED_WORK_AREA_SOURCE, X11_PIXEL_SCALE,
    first_active_rotation, first_output_identity, fullscreen_output_for_frame, hide_serial_numbers,
    output_id_from_identity, output_storage_keys, parse_edid,
};
mod classify;
pub mod confirm;
#[cfg(target_os = "linux")]
mod desktop_name;
pub mod driver;
pub mod endpoint;
mod error;
pub mod events;
#[cfg(target_os = "linux")]
pub use desktop_name::app_display_name;
pub mod facets;
pub mod inspection;
pub mod integration;
pub mod inventory;
mod ipc_fault;
pub mod ipc_trust;
pub mod limits;
pub mod link;
pub mod operation;
pub mod package;
pub mod pipeline;
pub mod registry;
mod rule_destination;
mod session;
pub mod snapshot_cache;
pub mod timing;
pub mod trace;
mod tracker;
/// Wake channels that let a background thread interrupt the session loop.
pub mod wake {
    #[cfg(windows)]
    pub mod descriptor;
    #[cfg(unix)]
    pub mod pipe;
}
pub use classify::{Classify, ErrorClass, FaultKind};
pub use error::{OpFailure, ReadFailure};

pub use capabilities::{
    Availability, AvailabilityReason, BackendOperation, CapabilityReport, OperationCapability,
    OperationSet, SupportProfile, TILING_REQUIRED, WindowFact, WindowFactSet,
};
pub use driver::{Judgment, Mechanism, OperationContext, RequestDecision, RereadMutation, drive};
pub use endpoint::{CompositorEndpoint, EndpointError, EndpointNotice};
pub use events::drag::{DragStep, DragTracker, HeldDrags};
pub use events::gate::{EventEffect, EventGate, EventSequenceGap, Intake, SequencedEvent};
pub use events::pick::PickDeadline;
pub use events::queue::{EVENT_QUEUE_LIMIT, EventQueue, Eviction, ResyncTracker, Slot};
pub use events::shell::ShellEvent;
pub use events::sink::{EventSink, Lifecycle, SinkEvent};
pub use events::{SessionInvalidation, TrustWatch};
pub use facets::DecorationRefusal;
pub use facets::ScreenSpace;
pub use facets::{
    BindingCollision, BindingOwner, DecorationFacet, DecorationOutcome, Decorations, FocusOutcome,
    FocusPlan, FrameExtents, GeometryOutcome, GeometryRequest, GeometryStatus, GeometrySubmit,
    GlobalHotkeyRegister, GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyRegistrar,
    HotkeyRepeatPolicy, HotkeyUnregisterOutcome, IndexedCollision, KeyBinding, KeyChord,
    MaximumClientSize, MinimumClientSize, Modifiers, OutputEnumeration, OutputGeometry, OutputId,
    OutputInfo, OutputStorageKey, PickerFacet, PlannedEntry, PlannedRegistration, PointerPosition,
    ProtocolKeymap, RestoreFailurePolicy, ShortcutAction, Snapshot, UnresolvedReason, WarpOutcome,
    WindowAbove, WindowAboveOutcome, WindowBackground, WindowBackgroundOutcome, WindowFacts,
    WindowFocusRead, WindowFocusRequest, WindowInfo, WindowMaximize, WindowMetadata,
    WindowMinimize, WindowSizeLimits, WindowSizeLimitsRead, WindowState, WindowSticky,
    WindowStickyOutcome, WindowType, WindowWorkspaceMove, WindowWorkspaceMoveOutcome,
    WorkAreaSource, WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
    confirm_focus, hotkey_repeat_policy, plan_focus, plan_shortcut_registration, register_hotkeys,
    unregister_hotkeys,
};
pub use inspection::{
    AppDebugInfo, EnvironmentDebugInfo, InspectionFacet, InspectionRequest, InspectionScope,
    MAX_DESKTOPS, MonitorDebugInfo, REDACTED_TITLE, RawInspectedWindow, RawInspectionSource,
    TitleVisibility, UNKNOWN_APP, WindowDebugInfo, evaluate_inspected_window,
    every_foreign_app_unlisted, inspected_window_kind, resolve_window_workspace,
    resolved_application_name, select_client_list, skip_malformed_window, sort_outputs_by_id,
    validated_desktop_count, window_is_resizable, window_membership_or_active,
};
pub use inventory::inventory_events;
pub use ipc_fault::{IpcFault, fault_error};
pub use ipc_trust::{PeerAttestor, PeerRefusal};
pub use operation::{
    DiagnosticCode, OperationId, OperationRefusal, OperationResult, SettleBudgets, SettlePolicy,
    Unanswered,
};
pub use package::{
    CompositorPackage, PackageDescriptor, PackageError, PackageInstallOutcome,
    PackageRemoveOutcome, PackageStatus,
};
pub use registry::DropTarget;
pub use registry::{
    BackendError, BackendEvent, BackendFactory, BackendRegistry, BackendSession, BackendSlug,
    BackendTick, DegradedReason, IntegrationKind, NativeSessionFacts, ObservationFailure,
    ObservationStage, PermissionGate, PermissionStatus, Probe, SessionDriver, SessionFacts,
    SupportTier, UnavailableReason, UnsupportedReason, unknown_output, unsupported_operation,
    validate_required_operations,
};
pub use rule_destination::{
    RuleDestinationCapability, RuleDestinationPlan, RuleDestinationStep,
    RuleDestinationUnavailable, RuleMonitorResolution, RuleWorkspaceReach, resolve_rule_monitor,
};
#[cfg(any(unix, windows))]
pub use session::WakeDescriptor;
pub use session::{FACET_OPERATIONS, Facet, WokenShortcut};
pub use snapshot_cache::SnapshotCache;
pub use tracker::{Heartbeat, TopLevelTracker};
#[cfg(unix)]
pub use wake::pipe::{DrainOutcome, WakePipe, WakeSender};

/// Opaque window identity, re-exported so adapters need not depend on the core
/// layout module directly.
pub use tessera_core::layout::WindowId;

pub use limits::{BYTES_BURST, BYTES_PER_SECOND, RATE_BURST, RATE_PER_SECOND};
pub use limits::{MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE};

/// A peer's request and byte token buckets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Buckets {
    pub tokens: f64,
    pub byte_tokens: f64,
}

/// Refills both buckets by `elapsed` seconds (capped at the burst), then charges one request and
/// `bytes`. `None` when either bucket is short: the peer is flooding and gets dropped.
#[must_use]
pub fn admit(buckets: Buckets, elapsed: f64, bytes: f64) -> Option<Buckets> {
    let tokens = (buckets.tokens + elapsed * RATE_PER_SECOND).min(RATE_BURST);
    let byte_tokens = (buckets.byte_tokens + elapsed * BYTES_PER_SECOND).min(BYTES_BURST);
    (tokens >= 1.0 && byte_tokens >= bytes).then_some(Buckets {
        tokens: tokens - 1.0,
        byte_tokens: byte_tokens - bytes,
    })
}
/// Facet gate shared by the opt-in adapters: the facet is offered only when its operation is announced.
#[must_use]
pub fn gate<T: ?Sized>(declared: bool, session: &T) -> Option<&T> {
    declared.then_some(session)
}

#[cfg(test)]
mod tests {
    use super::gate;

    #[test]
    fn gate_offers_facet_only_when_declared() {
        let session = 42_u8;
        assert!(gate(false, &session).is_none());
        assert_eq!(gate(true, &session), Some(&42_u8));
    }
}
