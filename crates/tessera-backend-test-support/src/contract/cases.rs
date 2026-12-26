// SPDX-License-Identifier: GPL-3.0-or-later
//! The data-driven table of the semantic contract cases.

use super::conformance::Check;
use super::decorations::decorations_case;
use super::focus::{focus_case, focus_minimized_case, focus_noop_case, focus_read_case};
use super::geometry::{
    confirmation_correlates_case, geometry_case, maximize_case, minimize_case, unmaximize_case,
};
use super::inspection::inspection_case;
use super::outputs::{output_watch_case, outputs_case};
use super::picker::picker_case;
use super::session::inventory_case;
use super::shortcuts::shortcuts_case;
use super::workspace::{
    above_case, background_case, sticky_case, workspace_activate_case, workspace_list_case,
    workspace_move_case,
};
use super::{ContractCase, ContractFixture, ContractSubject};
use tessera_backend::capabilities::BackendOperation;

/// A session that offers the pointer facet must answer the position the platform holds, never an
/// error or a point it made up.
fn pointer_case(subject: &ContractSubject<'_>, fixture: &ContractFixture) -> Vec<String> {
    let Some(pointer) = subject.pointer_position else {
        return vec!["outputs.pointer-operation-missing".to_owned()];
    };
    match (pointer.pointer(), fixture.native.pointer) {
        (Err(error), _) => vec![format!("outputs.pointer-failed: {error}")],
        (Ok(_), None) => vec!["outputs.pointer-not-judged: no native pointer".to_owned()],
        (Ok(read), Some(native)) if read != native => vec![format!(
            "outputs.pointer-misreported: native {native:?}, read {read:?}"
        )],
        (Ok(_), Some(_)) => Vec::new(),
    }
}

/// A session that offers the size-limits facet must read the limits the managed window declares
/// to the platform, and a window must not declare a minimum wider than its maximum.
fn size_limits_case(subject: &ContractSubject<'_>, fixture: &ContractFixture) -> Vec<String> {
    let Some(limits) = subject.window_size_limits else {
        return vec!["inventory.size-limits-operation-missing".to_owned()];
    };
    let read = match limits.size_limits(fixture.window) {
        Ok(read) => read,
        Err(error) => return vec![format!("inventory.size-limits-failed: {error}")],
    };
    let mut found = Vec::new();
    if let (Some(min), Some(max)) = (read.minimum, read.maximum)
        && ((max.width != 0 && min.width > max.width)
            || (max.height != 0 && min.height > max.height))
    {
        found.push("inventory.size-limits-minimum-above-maximum".to_owned());
    }
    match fixture.native.size_limits {
        None => found.push("inventory.size-limits-not-judged: no native limits".to_owned()),
        Some(native) if native != read => found.push(format!(
            "inventory.size-limits-misreported: native {native:?}, read {read:?}"
        )),
        Some(_) => {}
    }
    found
}

/// Every semantic contract case, in the order they run: the observations come
/// first, while the session still holds the native facts its fixture was read
/// with (a focus request warps the pointer, a switch moves the workspace).
/// Among the requests, un-maximizing comes first and maximizing near the end,
/// because a maximized window ignores the frame it is given.
/// The last focus request uses a separate minimized window because the main
/// window may refuse focus after being kept above.
pub const CASES: &[ContractCase] = &[
    ContractCase {
        id: Check::Inventory,
        operation: BackendOperation::WindowEnumerate,
        also_covers: &[
            BackendOperation::WindowObserve,
            BackendOperation::WindowGeometryRead,
            // Fullscreen is session-served, without a facet: the zoom path
            // observes it through this inventory.
            BackendOperation::WindowFullscreen,
        ],
        rule: "inventory",
        check: inventory_case,
    },
    ContractCase {
        id: Check::FocusRead,
        operation: BackendOperation::WindowFocusRead,
        also_covers: &[],
        rule: "focus",
        check: focus_read_case,
    },
    ContractCase {
        id: Check::WorkspaceList,
        operation: BackendOperation::WorkspaceEnumerate,
        also_covers: &[BackendOperation::WorkspaceObserve],
        rule: "workspace",
        check: workspace_list_case,
    },
    ContractCase {
        id: Check::Pointer,
        operation: BackendOperation::PointerRead,
        also_covers: &[],
        rule: "outputs",
        check: pointer_case,
    },
    ContractCase {
        id: Check::SizeLimits,
        operation: BackendOperation::WindowSizeLimitsRead,
        also_covers: &[],
        rule: "inventory",
        check: size_limits_case,
    },
    ContractCase {
        id: Check::Outputs,
        operation: BackendOperation::OutputEnumerate,
        also_covers: &[BackendOperation::OutputGeometryRead],
        rule: "outputs",
        check: outputs_case,
    },
    ContractCase {
        id: Check::Unmaximize,
        operation: BackendOperation::WindowUnmaximize,
        also_covers: &[],
        rule: "geometry",
        check: unmaximize_case,
    },
    ContractCase {
        id: Check::Placement,
        operation: BackendOperation::WindowMove,
        also_covers: &[BackendOperation::WindowResize],
        rule: "geometry",
        check: geometry_case,
    },
    ContractCase {
        id: Check::PlacementConfirmation,
        operation: BackendOperation::WindowMove,
        also_covers: &[BackendOperation::WindowResize],
        rule: "geometry",
        check: confirmation_correlates_case,
    },
    ContractCase {
        id: Check::FocusRequest,
        operation: BackendOperation::WindowFocusRequest,
        also_covers: &[],
        rule: "focus",
        check: focus_case,
    },
    ContractCase {
        id: Check::FocusNoop,
        operation: BackendOperation::WindowFocusRequest,
        also_covers: &[],
        rule: "focus",
        check: focus_noop_case,
    },
    ContractCase {
        id: Check::WorkspaceActivate,
        operation: BackendOperation::WorkspaceActivate,
        also_covers: &[],
        rule: "workspace",
        check: workspace_activate_case,
    },
    ContractCase {
        id: Check::WorkspaceMove,
        operation: BackendOperation::WindowWorkspaceMove,
        also_covers: &[],
        rule: "workspace",
        check: workspace_move_case,
    },
    ContractCase {
        id: Check::Sticky,
        operation: BackendOperation::WindowSticky,
        also_covers: &[],
        rule: "workspace",
        check: sticky_case,
    },
    ContractCase {
        id: Check::Above,
        operation: BackendOperation::WindowAbove,
        also_covers: &[],
        rule: "stacking",
        check: above_case,
    },
    ContractCase {
        id: Check::Background,
        operation: BackendOperation::WindowBackground,
        also_covers: &[],
        rule: "stacking",
        check: background_case,
    },
    ContractCase {
        id: Check::OutputWatch,
        operation: BackendOperation::OutputObserve,
        also_covers: &[],
        rule: "outputs",
        check: output_watch_case,
    },
    ContractCase {
        id: Check::Shortcuts,
        operation: BackendOperation::GlobalHotkeyRegister,
        also_covers: &[BackendOperation::GlobalHotkeyUnregister],
        rule: "shortcut",
        check: shortcuts_case,
    },
    ContractCase {
        id: Check::Inspection,
        operation: BackendOperation::WindowInspect,
        also_covers: &[],
        rule: "inspection",
        check: inspection_case,
    },
    ContractCase {
        id: Check::Decorations,
        operation: BackendOperation::DecorationSet,
        also_covers: &[BackendOperation::DecorationRead],
        rule: "decorations",
        check: decorations_case,
    },
    ContractCase {
        id: Check::Picker,
        operation: BackendOperation::WindowPick,
        also_covers: &[],
        rule: "picker",
        check: picker_case,
    },
    ContractCase {
        id: Check::Maximize,
        operation: BackendOperation::WindowMaximize,
        also_covers: &[],
        rule: "geometry",
        check: maximize_case,
    },
    ContractCase {
        id: Check::Minimize,
        operation: BackendOperation::WindowMinimize,
        also_covers: &[],
        rule: "geometry",
        check: minimize_case,
    },
    ContractCase {
        id: Check::FocusMinimized,
        operation: BackendOperation::WindowFocusRequest,
        also_covers: &[],
        rule: "focus.minimized",
        check: focus_minimized_case,
    },
];
