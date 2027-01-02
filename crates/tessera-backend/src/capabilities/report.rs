// SPDX-License-Identifier: GPL-3.0-or-later
//! The declaration of one operation, the per-operation capability report of the selected session, and the tiling-minimum check.

use std::fmt;

use super::{BackendOperation, OperationSet, WindowFactSet};
use crate::error::{BackendError, DegradedReason, IntegrationKind, UnsupportedReason};
use crate::operation::DiagnosticCode;
use crate::registry::{BackendSlug, Probe};
use crate::session::SessionDriver;

/// How an operation is reached on this profile (§3.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Availability {
    /// A public platform API, with no extra component to install.
    Native,
    /// The operation works, through a reduced-fidelity path.
    Degraded(DegradedReason),
    /// No safe, supported mechanism reaches the operation here.
    Unavailable,
}

impl Availability {
    /// Whether the operation can be attempted at all.
    #[must_use]
    pub fn is_available(&self) -> bool {
        !matches!(self, Self::Unavailable)
    }

    /// The declared reason of a reduced-fidelity operation.
    #[must_use]
    pub const fn degraded_reason(&self) -> Option<&DegradedReason> {
        match self {
            Self::Degraded(reason) => Some(reason),
            _ => None,
        }
    }

    /// Stable short identifier for logs and diagnostics.
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Degraded(_) => "degraded",
            Self::Unavailable => "unavailable",
        }
    }
}

impl fmt::Display for Availability {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Native => formatter.write_str("native"),
            Self::Degraded(reason) => write!(formatter, "degraded ({reason})"),
            Self::Unavailable => formatter.write_str("unavailable"),
        }
    }
}

/// The run-time condition that makes an operation unavailable on a session whose adapter
/// implements it: the one list of causes every adapter names its gaps with.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum AvailabilityReason {
    /// The compositor integration of this `kind` is not installed, loaded or connected.
    #[error("the {kind} integration is absent")]
    IntegrationAbsent { kind: IntegrationKind },
    /// The platform withholds the operation until the user grants a permission.
    #[error("a permission the user has not granted is missing")]
    PermissionMissing,
    /// The platform or the integration is older than the operation needs.
    #[error("the platform or integration is older than {required}")]
    VersionTooOld { required: &'static str },
    /// This profile has no mechanism for the operation.
    #[error("the profile has no mechanism for the operation")]
    ProfileUnsupported,
}

/// The declaration of one operation on the active profile (§3.2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationCapability {
    /// How the operation is reached here.
    pub availability: Availability,
    /// The stable code a refusal or an absence carries.
    pub diagnostic: Option<DiagnosticCode>,
    /// Why the operation is unavailable; `None` while it can be attempted.
    pub reason: Option<UnsupportedReason>,
    /// The run-time condition behind an unavailable operation, when the adapter names one.
    pub condition: Option<AvailabilityReason>,
}

impl OperationCapability {
    /// The declaration of an operation the adapter does not offer.
    #[must_use]
    pub fn unavailable() -> Self {
        Self {
            availability: Availability::Unavailable,
            diagnostic: Some(DiagnosticCode::OperationAbsent),
            reason: Some(UnsupportedReason::NotImplemented),
            condition: None,
        }
    }

    /// The declaration of an operation the adapter performs natively.
    #[must_use]
    pub fn native() -> Self {
        Self {
            availability: Availability::Native,
            diagnostic: None,
            reason: None,
            condition: None,
        }
    }
}

/// The per-operation capability report of the selected session.
///
/// Always derived from an [`OperationSet`], never assembled by hand, so a
/// report cannot claim more than the adapter implements. A session's report is derived from
/// the facets it serves ([`Self::from_session`]).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapabilityReport {
    entries: [OperationCapability; BackendOperation::ALL.len()],
    observable_facts: WindowFactSet,
}

impl CapabilityReport {
    /// Builds the report of a session that offers exactly `operations`.
    #[must_use]
    pub fn from_operations(operations: OperationSet) -> Self {
        let entries = BackendOperation::ALL.map(|operation| {
            if operations.contains(operation) {
                OperationCapability::native()
            } else {
                OperationCapability::unavailable()
            }
        });
        Self {
            entries,
            observable_facts: WindowFactSet::all(),
        }
    }

    /// The report of `driver` as it serves right now: the operations of the facets it hands
    /// out ([`OperationSet::served_by`]) and the window facts it observes. `detail` names the
    /// degradations, reasons and conditions its probe found; it adds no operation.
    #[must_use]
    pub fn from_session<D: SessionDriver + ?Sized>(driver: &D, detail: &Probe) -> Self {
        let mut report = Self::from_operations_with_degradation(
            OperationSet::served_by(driver),
            detail.degraded_operations(),
        )
        .with_unavailable_reasons(detail.unavailable_reasons())
        .with_conditions(detail.conditions());
        report.observable_facts = driver.observable_facts();
        report
    }

    /// The window facts the session ever reports `Known`; any other fact is always
    /// `Unknown(Unsupported)`.
    #[must_use]
    pub const fn observable_facts(&self) -> WindowFactSet {
        self.observable_facts
    }

    /// Builds the report with declared reductions of fidelity.
    #[must_use]
    pub fn from_operations_with_degradation(
        operations: OperationSet,
        degraded: &[(BackendOperation, DegradedReason)],
    ) -> Self {
        let mut report = Self::from_operations(operations);
        for (operation, reason) in degraded {
            if operations.contains(*operation) && Self::degradation_applies_to(*operation, reason) {
                report.entries[Self::index(*operation)].availability =
                    Availability::Degraded(reason.clone());
            }
        }
        report
    }

    pub(crate) fn degradation_applies_to(
        operation: BackendOperation,
        reason: &DegradedReason,
    ) -> bool {
        match reason {
            DegradedReason::PhysicalOutputsOnly => matches!(
                operation,
                BackendOperation::OutputEnumerate
                    | BackendOperation::OutputGeometryRead
                    | BackendOperation::OutputObserve
            ),
            DegradedReason::ShortcutInventoryUnreadable => {
                operation == BackendOperation::GlobalHotkeyRegister
            }
            DegradedReason::InputControlPermissionMissing => matches!(
                operation,
                BackendOperation::WindowMove
                    | BackendOperation::WindowResize
                    | BackendOperation::WindowInspect
            ),
            DegradedReason::DragDropPolled => {
                matches!(
                    operation,
                    BackendOperation::WindowMove | BackendOperation::WindowResize
                )
            }
            DegradedReason::IntegrationDrifted { .. } => true,
        }
    }

    /// Names why unavailable operations are unavailable on this profile; an operation that
    /// is available keeps no reason, and one not named keeps the default
    /// [`UnsupportedReason::NotImplemented`].
    #[must_use]
    pub fn with_unavailable_reasons(
        mut self,
        reasons: &[(BackendOperation, UnsupportedReason)],
    ) -> Self {
        for (operation, reason) in reasons {
            let entry = &mut self.entries[Self::index(*operation)];
            if !entry.availability.is_available() {
                entry.reason = Some(reason.clone());
            }
        }
        self
    }

    /// Names the run-time condition behind each unavailable operation; an operation that is
    /// available keeps none.
    #[must_use]
    pub fn with_conditions(
        mut self,
        conditions: &[(BackendOperation, AvailabilityReason)],
    ) -> Self {
        for (operation, condition) in conditions {
            let entry = &mut self.entries[Self::index(*operation)];
            if !entry.availability.is_available() {
                entry.condition = Some(*condition);
            }
        }
        self
    }

    /// The run-time condition behind an unavailable operation, when one is named.
    #[must_use]
    pub fn condition(&self, operation: BackendOperation) -> Option<&AvailabilityReason> {
        self.capability(operation).condition.as_ref()
    }

    /// Why an operation is unavailable; `None` when it is available.
    #[must_use]
    pub fn unavailable_reason(&self, operation: BackendOperation) -> Option<&UnsupportedReason> {
        self.capability(operation).reason.as_ref()
    }

    fn index(operation: BackendOperation) -> usize {
        operation as usize
    }

    /// The declaration of one operation.
    #[must_use]
    pub fn capability(&self, operation: BackendOperation) -> &OperationCapability {
        &self.entries[Self::index(operation)]
    }

    /// The availability of one operation.
    #[must_use]
    pub fn availability(&self, operation: BackendOperation) -> &Availability {
        &self.capability(operation).availability
    }

    /// Whether one operation can be attempted.
    #[must_use]
    pub fn is_available(&self, operation: BackendOperation) -> bool {
        self.capability(operation).availability.is_available()
    }

    /// Whether [`BackendEvent::WorkspaceChanged`] of the workspace already in use is a switch.
    ///
    /// A session that lists no workspaces (macOS Spaces) has one, so a switch can only name it
    /// again. In a session that lists them, the same workspace says that the list changed, not
    /// that the user moved: GNOME adds one when a window closes, the layout card included, and a
    /// card that answered it would call the next.
    ///
    /// [`BackendEvent::WorkspaceChanged`]: crate::BackendEvent::WorkspaceChanged
    #[must_use]
    pub fn switch_names_the_same_workspace(&self) -> bool {
        !self.is_available(BackendOperation::WorkspaceEnumerate)
    }

    /// Operations this report marks as available.
    #[must_use]
    pub fn operations(&self) -> OperationSet {
        let mut set = OperationSet::empty();
        for operation in BackendOperation::ALL {
            if self.is_available(operation) {
                set = set.with(operation);
            }
        }
        set
    }

    /// Operations this report marks as unavailable, in report order.
    #[must_use]
    pub fn unavailable(&self) -> Vec<BackendOperation> {
        BackendOperation::ALL
            .into_iter()
            .filter(|&operation| !self.is_available(operation))
            .collect()
    }

    /// One-line, stable rendering for logs and diagnostics.
    #[must_use]
    pub fn describe(&self) -> String {
        BackendOperation::ALL
            .into_iter()
            .map(|operation| format!("{operation}={}", self.availability(operation)))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// Rejects a probe whose served operations cannot support tiling, naming the
/// operation that is missing.
///
/// `operations` is what the adapter actually serves: every atomic operation in
/// [`BackendOperation::TILING_REQUIRED`] must be present.
pub fn validate_required_operations(
    id: BackendSlug,
    operations: OperationSet,
) -> Result<(), BackendError> {
    match operations.missing_tiling_requirements().first() {
        None => Ok(()),
        Some(operation) => Err(BackendError::missing_required_operation(id, *operation)),
    }
}
