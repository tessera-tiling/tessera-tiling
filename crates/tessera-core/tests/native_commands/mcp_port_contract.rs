// SPDX-License-Identifier: GPL-3.0-or-later
//! MCP port contract: core error codes and outcome wire shape.

use serde_json::json;
use tessera_core::error::CoreError;
use tessera_core::geometry::Direction;
use tessera_core::layout::{LayoutError, WindowId};
use tessera_core::mcp::{Basis, Outcome, RejectCode, UnconfirmedReason, reject_code};
use tessera_core::model::OutputId;

fn code(error: CoreError) -> String {
    serde_json::to_value(reject_code(&error))
        .unwrap()
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn reject_code_covers_every_core_error() {
    let cases = [
        (CoreError::UnknownWindow(WindowId::new(1)), "unknown_window"),
        (CoreError::UnknownOutput(OutputId::new(1)), "unknown_output"),
        (CoreError::NoActiveWindow, "no_active_window"),
        (CoreError::NoTiledWindows, "no_tiled_windows"),
        (
            CoreError::NoWindowInDirection(Direction::Left),
            "no_window_in_direction",
        ),
        (CoreError::InvalidMainPaneCount, "invalid_main_pane_count"),
        (
            CoreError::EmptyConfiguredLayouts,
            "empty_configured_layouts",
        ),
        (CoreError::InvalidResizeStep, "invalid_resize_step"),
        (CoreError::InvalidScreenIndex(9), "invalid_screen_index"),
        (CoreError::NoOutputs, "no_outputs"),
        (
            CoreError::WorkspaceTopologyUnavailable,
            "workspace_topology_unavailable",
        ),
        (CoreError::InvalidWorkspace(9), "invalid_workspace"),
        (
            CoreError::OutputWithoutWorkspaces(tessera_core::model::OutputId::new(2)),
            "workspace_topology_unavailable",
        ),
        (CoreError::Unhandled, "unavailable"),
        (
            CoreError::Layout(LayoutError::InvalidMainPaneRatio),
            "layout",
        ),
    ];
    for (error, expected) in cases {
        assert_eq!(code(error), expected);
    }
}

#[test]
fn outcome_serializes_to_the_wire_shape() {
    let wire = |outcome: Outcome| serde_json::to_value(outcome).unwrap();
    assert_eq!(
        wire(Outcome::Confirmed {
            basis: Basis::Backend
        }),
        json!({"outcome": "confirmed", "basis": "backend"})
    );
    assert_eq!(
        wire(Outcome::Unconfirmed {
            reason: UnconfirmedReason::Timeout,
            windows: vec![],
            detail: None
        }),
        json!({"outcome": "unconfirmed", "reason": "timeout"})
    );
    assert_eq!(
        wire(Outcome::Unconfirmed {
            reason: UnconfirmedReason::Divergence,
            windows: vec![WindowId::new(3)],
            detail: None
        }),
        json!({"outcome": "unconfirmed", "reason": "divergence", "windows": [3]})
    );
    assert_eq!(
        wire(Outcome::Rejected {
            code: RejectCode::InvalidWorkspace,
            detail: None
        }),
        json!({"outcome": "rejected", "code": "invalid_workspace", "detail": null})
    );
    assert_eq!(wire(Outcome::NoChange), json!({"outcome": "no_change"}));
    assert_eq!(
        wire(Outcome::Unsupported {
            facet: "sticky".into()
        }),
        json!({"outcome": "unsupported", "facet": "sticky"})
    );
}
