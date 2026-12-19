// SPDX-License-Identifier: GPL-3.0-or-later
//! Backend errors and the helpers adapters build them with.
//!
//! No variant reports a failed operation as success.

use tessera_core::layout::WindowId;

use crate::capabilities::BackendOperation;
use crate::classify::{Classify, ErrorClass, FaultKind};
use crate::facets::OutputId;
use crate::operation::DiagnosticCode;
use crate::registry::BackendSlug;

/// What a failed window read says about the window's continued existence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadFailure {
    /// The failure may be temporary; the read is worth repeating.
    Transient,
    /// The identity no longer names a live window.
    Gone,
    /// The failure does not establish whether the window is still live.
    Other,
}

/// Why a factory refuses the current session.
///
/// A typed cause, not prose: the presentation layer maps each variant to a
/// catalog message plus arguments. The `Display` text is the technical spelling
/// for logs and `Debug` only; it never reaches the user.
///
/// A closed catalogue: each adapter's reasons are listed here so every one has a catalog message.
///
/// Add a variant only for a cause the contract distinguishes (something the
/// user or a probe can act on differently). A backend-specific failure carries
/// its technical text in a `detail: String`, as [`Self::InspectionSessionFailed`]
/// and `Self::Win32ClientUnavailable` do, instead of growing this enum.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum UnavailableReason {
    /// The display server connection could not be opened.
    #[error("cannot connect to the display server")]
    DisplayConnectionFailed,
    /// The connection setup lists no screen.
    #[error("the connection setup contains no selected screen")]
    DisplayScreenMissing,
    /// The protocol's shared names could not be interned.
    #[error("cannot intern the protocol atoms")]
    ProtocolAtomsUnavailable,
    /// The root window names no supporting window manager: none runs.
    #[error("the supporting window manager check is absent")]
    WindowManagerCheckAbsent,
    /// Another window manager owns the session.
    #[error("window manager is {found:?}, not {expected}")]
    WrongWindowManager {
        expected: &'static str,
        found: String,
    },
    /// Reading the window manager name failed; `detail` is the technical cause.
    #[error("cannot read the window manager name: {detail}")]
    WindowManagerQueryFailed { detail: String },
    /// The compositor integration of this `kind` is not installed, loaded or connected.
    #[error("the {kind} integration is absent or not connected")]
    IntegrationAbsent { kind: IntegrationKind },
    /// The integration answered with an incompatible protocol version or plugin id; `detail`
    /// is the cause.
    #[error("the {kind} integration is incompatible: {detail}")]
    IntegrationIncompatible {
        kind: IntegrationKind,
        detail: String,
    },
    /// The integration's peer cannot be proven genuine: it is not the expected one.
    #[error("the {kind} integration is not verified: {detail}")]
    PeerUnverified {
        kind: IntegrationKind,
        detail: String,
    },
    /// The installed shell-extension copy is not proven to match the shipped one.
    #[error("the shell extension copy is not verified: {0}")]
    ExtensionIntegrity(ExtensionIntegrityFault),
    /// The integration refused this process as its controller: another controller holds the
    /// one slot, or this executable is not one it admits. `detail` is its reason.
    #[error("the {kind} integration refused this process: {detail}")]
    PeerRefused {
        kind: IntegrationKind,
        detail: String,
    },
    /// The probe succeeded but lacks an operation tiling needs.
    #[error("missing required {operation} operation: the session cannot tile")]
    MissingRequiredOperation { operation: BackendOperation },
    /// The read-only inspection session could not open; `detail` is the technical cause.
    #[error("cannot open the inspection session: {detail}")]
    InspectionSessionFailed { detail: String },
    /// The platform client (event sources, hooks or helper window) could not start;
    /// `detail` is the technical cause.
    #[error("cannot start the platform client: {detail}")]
    ClientStartFailed { detail: String },
}

/// Why the installed shell-extension copy is not proven to match the shipped one.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum ExtensionIntegrityFault {
    /// No file at the installed path, so it cannot be compared with the shipped copy.
    #[error("{} not found", .path.display())]
    Missing { path: std::path::PathBuf },
    /// The installed bytes differ from the shipped ones.
    #[error("{} differs from the shipped copy", .path.display())]
    Drifted { path: std::path::PathBuf },
    /// The file exists but could not be read; `cause` is the I/O error text.
    #[error("cannot read {}: {cause}", .path.display())]
    Unreadable {
        path: std::path::PathBuf,
        cause: String,
    },
}

/// Which kind of compositor-side integration a reason is about.
///
/// The kind fixes whether the reader can repair the cause: only a [`Self::ShellExtension`]
/// is installed by the user.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, thiserror::Error)]
pub enum IntegrationKind {
    /// A component the user installs and enables in the compositor shell.
    #[error("shell extension")]
    ShellExtension,
    /// A script this process loads into the compositor itself.
    #[error("compositor script")]
    CompositorScript,
}

impl UnavailableReason {
    /// Whether the cause is a missing, outdated or unverified compositor component the
    /// user can install or repair. The registry opens the read-only preferences session
    /// for these so the reader can fix it; every other cause stays an error. Exhaustive on
    /// purpose: a new variant must pick a side.
    #[must_use]
    pub const fn awaits_installable_component(&self) -> bool {
        match self {
            Self::IntegrationAbsent { kind }
            | Self::IntegrationIncompatible { kind, .. }
            | Self::PeerUnverified { kind, .. }
            | Self::PeerRefused { kind, .. } => matches!(kind, IntegrationKind::ShellExtension),
            Self::ExtensionIntegrity(_) => true,
            Self::DisplayConnectionFailed
            | Self::DisplayScreenMissing
            | Self::ProtocolAtomsUnavailable
            | Self::WindowManagerCheckAbsent
            | Self::WrongWindowManager { .. }
            | Self::WindowManagerQueryFailed { .. }
            | Self::MissingRequiredOperation { .. }
            | Self::InspectionSessionFailed { .. }
            | Self::ClientStartFailed { .. } => false,
        }
    }

    /// Whether the cause is a compositor script that has not connected (yet, or any more): the
    /// daemon stays up without it and selects the backend again when the script returns,
    /// instead of exiting. An incompatible or unverified script stays an error.
    #[must_use]
    pub const fn awaits_connection(&self) -> bool {
        matches!(
            self,
            Self::IntegrationAbsent {
                kind: IntegrationKind::CompositorScript
            }
        )
    }
}

/// Why one operation runs at reduced fidelity on an otherwise available backend.
///
/// Typed like [`UnavailableReason`]: the presentation layer maps each variant
/// to a catalog message; the `Display` text is for logs and `Debug` only.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum DegradedReason {
    /// The output source exposes physical outputs but not logical monitors.
    #[error("physical outputs only; logical monitor grouping unavailable")]
    PhysicalOutputsOnly,
    /// The occupied-shortcut inventory cannot be listed.
    #[error("the occupied shortcut inventory cannot be read")]
    ShortcutInventoryUnreadable,
    /// The permission to control other applications' windows was not granted.
    #[error("window-control permission not granted: window move/resize unavailable")]
    InputControlPermissionMissing,
    /// Window drags follow the pointer by polling: the session cannot observe raw button releases.
    #[error("drag drop detected by pointer polling; raw input events unavailable")]
    DragDropPolled,
    /// The installed integration of this `kind` is not the one this build ships.
    #[error("the installed {kind} differs from the shipped one")]
    IntegrationDrifted { kind: IntegrationKind },
}

/// Why a session refuses an operation it has no way to perform.
///
/// A typed cause, not prose: the presentation layer maps each variant to a
/// catalog message plus arguments. The `Display` text is the technical spelling
/// for logs and `Debug` only; it never reaches the user.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum UnsupportedReason {
    /// The adapter has no implementation of the operation.
    #[error("not implemented by this adapter")]
    NotImplemented,
    /// A read-only inspection session cannot take a snapshot.
    #[error("a read-only inspection session does not snapshot")]
    InspectionSessionReadOnly,
    /// The output id names no connected output.
    #[error("output {output} is not connected")]
    OutputNotConnected { output: u64 },
    /// The platform only offers this through undocumented interfaces.
    #[error("only reachable through undocumented interfaces")]
    UndocumentedInterfaceRequired,
    /// The accessibility attribute exists but cannot be written on the window.
    #[error("{attribute} is not settable on this window")]
    AttributeNotSettable { attribute: &'static str },
    /// The window does not support the accessibility attribute at all.
    #[error("{attribute} is unsupported on this window")]
    AttributeUnsupported { attribute: &'static str },
    /// A platform call answered "unsupported" with this native error code.
    #[error("{call} is unsupported (code {code})")]
    PlatformCallUnsupported { call: &'static str, code: i32 },
    /// A mutation came back unsupported from the adapter.
    #[error("the operation was not applied ({reason})")]
    NotApplied { reason: crate::DiagnosticCode },
    /// The platform withholds the operation until the user grants a persistent permission.
    #[error("requires a persistent permission the user has not granted")]
    PermissionRequired,
    /// The platform has no public window-maximize API.
    #[error("the platform has no public window-maximize API")]
    NoPublicMaximizeApi,
    /// The platform has no public workspace API and Tessera uses no private one.
    #[error("the platform has no public workspace API")]
    NoPublicWorkspaceApi,
}

/// Explicit backend failure. No variant reports a failed operation as success.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BackendError {
    /// The requested backend is not compiled into this build.
    #[error("{}: backend={id}", self.code())]
    UnsupportedBackend { id: BackendSlug },
    /// The backend exists but its probe rejected the current session.
    #[error("{}: backend={id} reason={reason:?}", self.code())]
    UnavailableBackend {
        id: BackendSlug,
        reason: UnavailableReason,
    },
    /// No compiled-in backend can serve the current session.
    #[error("{}: reasons=[{}]", self.code(), format_reasons(.reasons))]
    NoAvailableBackend {
        reasons: Vec<(BackendSlug, UnavailableReason)>,
    },
    /// The session exists but does not implement the requested facet handle,
    /// or an non-outcome call (submit, inspection snapshot) is unsupported.
    /// Operation methods answer with
    /// `Ok(OperationResult::Unsupported)` instead of this variant.
    #[error("{}: operation={operation} reason={reason:?}", self.code())]
    UnsupportedOperation {
        operation: BackendOperation,
        reason: UnsupportedReason,
    },
    /// The capability behind the operation is not available in this session.
    #[error("{}: operation={operation} detail={detail}", self.code())]
    CapabilityUnavailable {
        operation: BackendOperation,
        detail: String,
    },
    /// The platform refused the operation until the user grants a permission.
    #[error("{}: operation={operation}", self.code())]
    PermissionRequired { operation: BackendOperation },
    /// A property or reply was structurally invalid.
    #[error("{}: property={property} detail={detail}", self.code())]
    Malformed { property: String, detail: String },
    /// A platform call for an operation failed. `kind` is what the caller reads; `detail` is
    /// the technical text for logs.
    #[error("{}: operation={operation} detail={detail}", self.code())]
    Protocol {
        operation: BackendOperation,
        kind: FaultKind,
        detail: String,
    },
    /// The window disappeared between two requests.
    #[error("{}: window={}", self.code(), .window.raw())]
    WindowGone { window: WindowId },
    /// The session observes no window inventory (a backend whose integration cannot be
    /// reached): there is no screen, window or workspace to report, and none is invented.
    #[error("{}", self.code())]
    NoInventory,
    /// The decorations operation exists, but the adapter refuses this window.
    #[error("{}: window={} reason={reason:?}", self.code(), .window.raw())]
    DecorationsRefused {
        window: WindowId,
        reason: crate::DecorationRefusal,
    },
}

fn format_reasons(reasons: &[(BackendSlug, UnavailableReason)]) -> String {
    reasons
        .iter()
        .map(|(id, reason)| format!("{id}={reason:?}"))
        .collect::<Vec<_>>()
        .join("; ")
}

impl BackendError {
    /// Operation this error is about, when it maps to one.
    ///
    /// Used by callers to disable an action instead of retrying it.
    pub fn operation(&self) -> Option<BackendOperation> {
        match self {
            Self::UnavailableBackend {
                reason: UnavailableReason::MissingRequiredOperation { operation },
                ..
            }
            | Self::UnsupportedOperation { operation, .. }
            | Self::CapabilityUnavailable { operation, .. } => Some(*operation),
            _ => None,
        }
    }

    /// Stable diagnostic code for this error. Presentation maps it to localized text.
    pub fn code(&self) -> DiagnosticCode {
        match self {
            Self::UnsupportedBackend { .. }
            | Self::UnavailableBackend {
                reason: UnavailableReason::MissingRequiredOperation { .. },
                ..
            }
            | Self::UnsupportedOperation { .. } => DiagnosticCode::OperationAbsent,
            Self::UnavailableBackend { .. }
            | Self::NoAvailableBackend { .. }
            | Self::NoInventory
            | Self::CapabilityUnavailable { .. } => DiagnosticCode::CapabilityUnavailable,
            Self::PermissionRequired { .. } => DiagnosticCode::PermissionRequired,
            Self::Malformed { .. } | Self::Protocol { .. } => DiagnosticCode::RequestFailed,
            Self::WindowGone { .. } => DiagnosticCode::ExternalChange,
            Self::DecorationsRefused { .. } => DiagnosticCode::ClientSideDecoratedRefused,
        }
    }

    /// What went wrong with the platform call, for the two variants that carry a fault.
    #[must_use]
    pub const fn fault_kind(&self) -> Option<FaultKind> {
        match self {
            Self::Protocol { kind, .. } => Some(*kind),
            Self::Malformed { .. } => Some(FaultKind::Malformed),
            Self::UnsupportedBackend { .. }
            | Self::UnavailableBackend { .. }
            | Self::NoAvailableBackend { .. }
            | Self::UnsupportedOperation { .. }
            | Self::CapabilityUnavailable { .. }
            | Self::PermissionRequired { .. }
            | Self::WindowGone { .. }
            | Self::NoInventory
            | Self::DecorationsRefused { .. } => None,
        }
    }

    pub fn malformed(property: impl Into<String>, detail: impl Into<String>) -> Self {
        Self::Malformed {
            property: property.into(),
            detail: detail.into(),
        }
    }

    /// The probe found backend `id` but it lacks an operation tiling needs.
    pub const fn missing_required_operation(id: BackendSlug, operation: BackendOperation) -> Self {
        Self::UnavailableBackend {
            id,
            reason: UnavailableReason::MissingRequiredOperation { operation },
        }
    }

    /// The platform refused `operation`: [`FaultKind::Refused`].
    pub fn protocol(operation: BackendOperation, detail: impl Into<String>) -> Self {
        Self::fault(operation, FaultKind::Refused, detail)
    }

    /// A platform call for `operation` failed in the way `kind` names.
    pub fn fault(operation: BackendOperation, kind: FaultKind, detail: impl Into<String>) -> Self {
        Self::Protocol {
            operation,
            kind,
            detail: detail.into(),
        }
    }

    /// A request on `window` the platform refused: [`Self::WindowGone`] when
    /// the refusal says the window no longer exists, otherwise a
    /// [`Self::Protocol`] naming `operation`.
    pub fn window_refusal(
        window: WindowId,
        operation: BackendOperation,
        window_vanished: bool,
        detail: impl Into<String>,
    ) -> Self {
        if window_vanished {
            Self::WindowGone { window }
        } else {
            Self::protocol(operation, detail)
        }
    }
}

impl Classify for BackendError {
    fn class(&self) -> ErrorClass {
        match self {
            Self::WindowGone { .. } => ErrorClass::Transient,
            Self::Protocol { kind, .. } => kind.class(),
            Self::Malformed { .. } => FaultKind::Malformed.class(),
            Self::PermissionRequired { .. } | Self::DecorationsRefused { .. } => {
                ErrorClass::Refused
            }
            Self::UnsupportedOperation { .. }
            | Self::CapabilityUnavailable { .. }
            | Self::NoInventory => ErrorClass::Permanent,
            Self::UnsupportedBackend { .. }
            | Self::UnavailableBackend { .. }
            | Self::NoAvailableBackend { .. } => ErrorClass::Fatal,
        }
    }
}

/// A failed operation, classified once by the backend: transient when its
/// [`ErrorClass`] says a retry may succeed (a window vanished), fatal otherwise.
/// The app maps either through its one id table and never decides this.
#[derive(Debug)]
pub enum OpFailure {
    Transient(BackendError),
    Fatal(BackendError),
}

impl From<BackendError> for OpFailure {
    fn from(error: BackendError) -> Self {
        if error.class().is_retryable() {
            Self::Transient(error)
        } else {
            Self::Fatal(error)
        }
    }
}

pub(crate) fn unsupported(operation: BackendOperation) -> BackendError {
    unsupported_operation(operation, UnsupportedReason::NotImplemented)
}

/// Rejects a probe that cannot support tiling, with the operation that is missing.
pub use crate::capabilities::validate_required_operations;

/// Convenience for adapters: `UnsupportedOperation` with a typed reason.
pub fn unsupported_operation(
    operation: BackendOperation,
    reason: UnsupportedReason,
) -> BackendError {
    BackendError::UnsupportedOperation { operation, reason }
}

/// Output helper so adapters can report "no such output" consistently.
pub fn unknown_output(output: OutputId) -> BackendError {
    unsupported_operation(
        BackendOperation::OutputGeometryRead,
        UnsupportedReason::OutputNotConnected {
            output: output.raw(),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_variant() -> Vec<(BackendError, ErrorClass)> {
        let window = WindowId::new(1);
        let operation = BackendOperation::WindowMove;
        let slug = BackendSlug::new("test");
        vec![
            (
                BackendError::UnsupportedBackend { id: slug },
                ErrorClass::Fatal,
            ),
            (
                BackendError::missing_required_operation(slug, operation),
                ErrorClass::Fatal,
            ),
            (
                BackendError::NoAvailableBackend {
                    reasons: Vec::new(),
                },
                ErrorClass::Fatal,
            ),
            (unsupported(operation), ErrorClass::Permanent),
            (
                BackendError::CapabilityUnavailable {
                    operation,
                    detail: String::new(),
                },
                ErrorClass::Permanent,
            ),
            (
                BackendError::PermissionRequired { operation },
                ErrorClass::Refused,
            ),
            (BackendError::malformed("p", "d"), ErrorClass::Permanent),
            (BackendError::protocol(operation, "d"), ErrorClass::Refused),
            (BackendError::WindowGone { window }, ErrorClass::Transient),
            (BackendError::NoInventory, ErrorClass::Permanent),
            (
                BackendError::DecorationsRefused {
                    window,
                    reason: crate::DecorationRefusal::WindowType,
                },
                ErrorClass::Refused,
            ),
        ]
    }

    #[test]
    fn every_error_variant_answers_its_class() {
        for (error, class) in every_variant() {
            assert_eq!(error.class(), class, "{error}");
        }
    }

    #[test]
    fn a_vanished_window_classifies_transient_and_every_other_failure_fatal() {
        assert!(matches!(
            OpFailure::from(BackendError::WindowGone {
                window: WindowId::new(1)
            }),
            OpFailure::Transient(BackendError::WindowGone { .. })
        ));
        let fatal = [
            BackendError::protocol(BackendOperation::WindowInspect, "x"),
            BackendError::malformed("p", "d"),
            unsupported(BackendOperation::WindowMove),
            BackendError::PermissionRequired {
                operation: BackendOperation::WindowMove,
            },
        ];
        for error in fatal {
            assert!(matches!(OpFailure::from(error), OpFailure::Fatal(_)));
        }
    }

    #[test]
    fn an_unsupported_operation_carries_a_typed_reason_not_prose() {
        assert!(matches!(
            unsupported(BackendOperation::WindowMove),
            BackendError::UnsupportedOperation {
                reason: UnsupportedReason::NotImplemented,
                ..
            }
        ));
        assert!(matches!(
            unknown_output(OutputId::new(7)),
            BackendError::UnsupportedOperation {
                reason: UnsupportedReason::OutputNotConnected { output: 7 },
                ..
            }
        ));
    }

    #[test]
    fn each_backend_error_maps_to_a_stable_diagnostic_code() {
        assert_eq!(
            unsupported(BackendOperation::WindowMove).code(),
            DiagnosticCode::OperationAbsent
        );
        assert_eq!(
            unknown_output(OutputId::new(7)).code(),
            DiagnosticCode::OperationAbsent
        );
        assert_eq!(
            BackendError::PermissionRequired {
                operation: BackendOperation::WindowMove,
            }
            .code(),
            DiagnosticCode::PermissionRequired
        );
        assert_eq!(
            BackendError::malformed("title", "not utf-8").code(),
            DiagnosticCode::RequestFailed
        );
        assert_eq!(
            BackendError::protocol(BackendOperation::WindowMove, "refused").code(),
            DiagnosticCode::RequestFailed
        );
        assert_eq!(
            BackendError::WindowGone {
                window: WindowId::new(7),
            }
            .code(),
            DiagnosticCode::ExternalChange
        );
    }
}
