// SPDX-License-Identifier: GPL-3.0-or-later
//! Regression tests for neutral semantics consumed by the application.

use tessera_backend::{Availability, BackendOperation, CapabilityReport, OperationSet};
use tessera_core::ApplicationIdentity;

#[test]
fn capability_report_names_each_unavailable_operation() {
    let operations = OperationSet::tiling_required();
    let report = CapabilityReport::from_operations(operations);
    for operation in BackendOperation::ALL {
        if operations.contains(operation) {
            assert!(report.is_available(operation));
        } else {
            assert!(matches!(
                report.availability(operation),
                Availability::Unavailable
            ));
            assert!(report.describe().contains(operation.as_str()));
        }
    }
}

#[test]
fn application_identity_selector_matches_literal_values_in_any_present_field() {
    let identity = ApplicationIdentity::new()
        .with_wm_class("xfce4-terminal")
        .with_bundle_id("com.example.terminal");

    assert!(identity.matches_any_field("*terminal*"));
    assert!(!identity.matches_any_field("*Terminal*"));
}
