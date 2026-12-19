// SPDX-License-Identifier: GPL-3.0-or-later
//! An inspection facet that fails every read, for the reports that must name each failure.

use tessera_backend::{
    AppDebugInfo, BackendError, BackendOperation, EnvironmentDebugInfo, InspectionFacet,
    InspectionRequest, InspectionScope, WindowDebugInfo,
};
use tessera_core::rules::WindowRuleSet;

/// A facet whose every read fails with a different error: a protocol miss, a missing
/// permission and a malformed property.
pub struct FailingInspectionFacet;

impl InspectionFacet for FailingInspectionFacet {
    fn windows(
        &self,
        _request: InspectionRequest,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        Err(BackendError::protocol(
            BackendOperation::WindowInspect,
            "no reply",
        ))
    }

    fn apps(
        &self,
        _scope: InspectionScope,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        Err(BackendError::PermissionRequired {
            operation: BackendOperation::WindowInspect,
        })
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Err(BackendError::Malformed {
            property: "desktop_count".to_owned(),
            detail: "negative".to_owned(),
        })
    }
}
