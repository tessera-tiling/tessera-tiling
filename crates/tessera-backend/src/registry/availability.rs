// SPDX-License-Identifier: GPL-3.0-or-later
//! Capability and availability decisions based on native observations.

use crate::capabilities::{BackendOperation, OperationSet, OutputEnumerationGate};
use crate::registry::{DegradedReason, Probe, UnsupportedReason};
use crate::session::Facet;

pub const MACOS_PRIMARY_IDENTITY: tessera_core::IdentityField =
    tessera_core::IdentityField::BundleId;

/// What the client reports about the host, named so a call site cannot swap two flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MacOsFeatures {
    /// Accessibility (TCC) permission is granted.
    pub trusted: bool,
    /// A display-reconfiguration producer is running.
    pub observes: bool,
    /// A Carbon hotkey registrar exists.
    pub hotkeys: bool,
    /// The client can run a pick by click.
    pub pick: bool,
    /// The client can read the pointer position.
    pub pointer: bool,
}

/// The operations the missing Accessibility permission degrades; none once trusted.
/// `WindowInspect` stays offered (the facet exists) but errors with `PermissionRequired`
/// untrusted, so the report says so.
fn degradation(trusted: bool) -> Vec<(BackendOperation, DegradedReason)> {
    if trusted {
        Vec::new()
    } else {
        [
            BackendOperation::WindowMove,
            BackendOperation::WindowInspect,
        ]
        .map(|operation| (operation, DegradedReason::InputControlPermissionMissing))
        .to_vec()
    }
}

/// Why the operations this adapter never offers, or offers only while trusted, are unavailable.
/// An operation not named here reads as not implemented.
fn unavailable_reasons(trusted: bool) -> Vec<(BackendOperation, UnsupportedReason)> {
    let mut reasons = vec![
        (
            BackendOperation::WindowMaximize,
            UnsupportedReason::NoPublicMaximizeApi,
        ),
        (
            BackendOperation::WindowUnmaximize,
            UnsupportedReason::NoPublicMaximizeApi,
        ),
    ];
    reasons.extend(
        [
            BackendOperation::WorkspaceEnumerate,
            BackendOperation::WorkspaceObserve,
            BackendOperation::WorkspaceActivate,
            BackendOperation::WindowWorkspaceMove,
        ]
        .map(|operation| (operation, UnsupportedReason::NoPublicWorkspaceApi)),
    );
    if !trusted {
        reasons.extend(
            [
                BackendOperation::WindowMove,
                BackendOperation::WindowResize,
                BackendOperation::WindowFocusRequest,
                BackendOperation::WindowMinimize,
                BackendOperation::WindowFullscreen,
                BackendOperation::WindowPick,
                BackendOperation::OutputObserve,
            ]
            .map(|operation| (operation, UnsupportedReason::PermissionRequired)),
        );
    }
    reasons
}

/// Builds the [`OperationSet`] that the probe advertises based on TCC trust.
///
/// `hotkeys` (a Carbon registrar exists) is independent of trust: `RegisterEventHotKey`
/// needs no TCC grant. `pick` (the client can run a pick by click) is advertised only while
/// trusted: the hit-test under the click is an Accessibility call. `pointer` (the client can
/// read the pointer position) is independent of trust: the location needs no grant.
#[must_use]
pub fn macos_supported_operations(features: MacOsFeatures) -> OperationSet {
    let MacOsFeatures {
        trusted,
        observes,
        hotkeys,
        pick,
        pointer,
    } = features;
    let mut facets = vec![
        Facet::WindowFocusRead,
        Facet::OutputEnumeration,
        Facet::OutputGeometry,
        Facet::Inspection,
    ];
    if pointer {
        facets.push(Facet::PointerPosition);
    }
    if hotkeys {
        facets.extend([Facet::HotkeyRegister, Facet::HotkeyUnregister]);
    }
    if trusted {
        facets.extend([
            Facet::GeometryRequest,
            Facet::WindowFocusRequest,
            Facet::WindowMinimize,
            Facet::WindowFullscreen,
        ]);
        if pick {
            facets.push(Facet::Picker);
        }
    }
    let ops = OperationSet::serving(&facets);
    if observes {
        ops.with(BackendOperation::OutputObserve)
    } else {
        ops
    }
}

/// The macOS capability report from a single observation of the client's features.
pub fn macos_probe(features: MacOsFeatures) -> Probe {
    let trusted = features.trusted;
    let ops = macos_supported_operations(features);
    let degraded = degradation(trusted);
    let probe = if degraded.is_empty() {
        Probe::available(ops)
    } else {
        Probe::available_degraded(ops, degraded)
    };
    probe.with_unavailable_reasons(unavailable_reasons(trusted))
}

/// The script's snapshot operation also exposes the facts carried by each page.
pub fn kwin_script_operations(commands: OperationSet) -> OperationSet {
    use BackendOperation as Op;
    if commands.contains(Op::WindowEnumerate) {
        commands
            .with(Op::WorkspaceEnumerate)
            .with(Op::WorkspaceObserve)
            .with(Op::WindowInspect)
            .with(Op::PointerRead)
            .with(Op::WindowSizeLimitsRead)
    } else {
        commands
    }
}

/// A running daemon that enumerates windows also supplies read-only inspection.
pub fn remote_inventory_probe(mut operations: OperationSet) -> Option<Probe> {
    if operations.is_empty() {
        return None;
    }
    if operations.contains(BackendOperation::WindowEnumerate) {
        operations = operations.with(BackendOperation::WindowInspect);
    }
    Some(Probe::available(operations))
}

/// Apply display and input observations to the X11 capability report.
pub fn x11_capability_probe(
    mut operations: OperationSet,
    outputs: OutputEnumerationGate,
    shortcut_inventory: bool,
    drag_release_events: bool,
) -> Probe {
    use BackendOperation as Op;
    let mut degraded = Vec::new();
    let output_operations = [
        Op::OutputEnumerate,
        Op::OutputGeometryRead,
        Op::OutputObserve,
    ];
    match outputs {
        OutputEnumerationGate::Logical => {}
        OutputEnumerationGate::Fallback(reason) => {
            degraded.extend(output_operations.map(|operation| (operation, reason.clone())));
        }
        OutputEnumerationGate::Refused => {
            for operation in output_operations {
                operations = operations.without(operation);
            }
        }
    }
    if !shortcut_inventory {
        degraded.push((
            Op::GlobalHotkeyRegister,
            DegradedReason::ShortcutInventoryUnreadable,
        ));
    }
    if !drag_release_events {
        degraded.extend(
            [Op::WindowMove, Op::WindowResize].map(|op| (op, DegradedReason::DragDropPolled)),
        );
    }
    if degraded.is_empty() {
        Probe::available(operations)
    } else {
        Probe::available_degraded(operations, degraded)
    }
}

#[cfg(test)]
mod tests;
