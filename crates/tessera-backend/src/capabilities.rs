// SPDX-License-Identifier: GPL-3.0-or-later
//! Capability declarations, one per atomic operation (§3.2).
//!
//! A backend reports a capability only when the matching operation is
//! implemented. The report therefore always derives from an
//! [`OperationSet`]: there is no code path that can advertise an operation the
//! adapter cannot perform, and no aggregate facet can hide an operation the
//! adapter does not offer.
//!
//! Every operation carries its own availability, diagnostic and reason, so a
//! partial adapter states exactly what it can do instead of failing as a whole.

mod facts;
mod operation;
mod report;

pub use facts::{WindowFact, WindowFactSet};

pub use operation::{BackendOperation, OperationSet, SupportProfile, TILING_REQUIRED};
pub use report::{
    Availability, AvailabilityReason, CapabilityReport, OperationCapability,
    validate_required_operations,
};

use crate::error::DegradedReason;

/// What a probe does with the negotiated `(major, minor)` version of the
/// platform API that enumerates outputs (`None`: the version query failed).
#[derive(Debug, PartialEq, Eq)]
pub enum OutputEnumerationGate {
    /// The API reports logical monitors directly.
    Logical,
    /// Only physical outputs are reachable; the operations are degraded.
    Fallback(DegradedReason),
    /// No safe mechanism reaches the outputs.
    Refused,
}

/// Whether a negotiated version reports logical monitors. The adapter supplies
/// the version that introduced them.
#[must_use]
pub fn has_logical_outputs(version: (u32, u32), logical_since: (u32, u32)) -> bool {
    version >= logical_since
}

/// Classifies a negotiated output-API version. The adapter supplies the
/// versions that introduce logical monitors and physical-output enumeration.
#[must_use]
pub fn output_enumeration_gate(
    version: Option<(u32, u32)>,
    logical_since: (u32, u32),
    physical_since: (u32, u32),
) -> OutputEnumerationGate {
    match version {
        Some(v) if has_logical_outputs(v, logical_since) => OutputEnumerationGate::Logical,
        Some(v) if v >= physical_since => {
            OutputEnumerationGate::Fallback(DegradedReason::PhysicalOutputsOnly)
        }
        _ => OutputEnumerationGate::Refused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unavailable_operation_keeps_a_declared_reason_and_an_available_one_none() {
        use crate::error::UnsupportedReason;
        let operations = OperationSet::from_slice(&[BackendOperation::WindowEnumerate]);
        let report = CapabilityReport::from_operations(operations).with_unavailable_reasons(&[
            (
                BackendOperation::WindowMove,
                UnsupportedReason::PermissionRequired,
            ),
            (
                BackendOperation::WindowEnumerate,
                UnsupportedReason::PermissionRequired,
            ),
        ]);
        assert_eq!(
            report.unavailable_reason(BackendOperation::WindowMove),
            Some(&UnsupportedReason::PermissionRequired)
        );
        assert_eq!(
            report.unavailable_reason(BackendOperation::WindowResize),
            Some(&UnsupportedReason::NotImplemented)
        );
        assert_eq!(
            report.unavailable_reason(BackendOperation::WindowEnumerate),
            None
        );
    }

    #[test]
    fn logical_outputs_begin_at_the_version_the_adapter_names() {
        assert!(!has_logical_outputs((1, 4), (1, 5)));
        assert!(has_logical_outputs((1, 5), (1, 5)));
        assert!(has_logical_outputs((2, 0), (1, 5)));
    }

    #[test]
    fn below_the_physical_version_or_without_one_the_gate_refuses() {
        assert_eq!(
            output_enumeration_gate(Some((1, 1)), (1, 5), (1, 2)),
            OutputEnumerationGate::Refused
        );
        assert_eq!(
            output_enumeration_gate(None, (1, 5), (1, 2)),
            OutputEnumerationGate::Refused
        );
        assert_eq!(
            output_enumeration_gate(Some((0, 9)), (1, 5), (1, 2)),
            OutputEnumerationGate::Refused
        );
    }

    #[test]
    fn between_the_physical_and_logical_versions_the_gate_falls_back() {
        for minor in [2, 4] {
            assert_eq!(
                output_enumeration_gate(Some((1, minor)), (1, 5), (1, 2)),
                OutputEnumerationGate::Fallback(DegradedReason::PhysicalOutputsOnly)
            );
        }
    }

    #[test]
    fn from_the_logical_version_on_the_gate_is_logical() {
        assert_eq!(
            output_enumeration_gate(Some((1, 5)), (1, 5), (1, 2)),
            OutputEnumerationGate::Logical
        );
        assert_eq!(
            output_enumeration_gate(Some((2, 0)), (1, 5), (1, 2)),
            OutputEnumerationGate::Logical
        );
    }
}
