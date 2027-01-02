// SPDX-License-Identifier: GPL-3.0-or-later
//! Builders for the values the tests feed the session.

use tessera_backend::facets::WindowMetadata;
use tessera_backend::{FrameExtents, OutputId, OutputInfo, Snapshot, WindowId, WindowInfo};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;
use tessera_ui::preferences::WorkspaceAssignmentRow;

use super::{SCREEN_A, SCREEN_B};

pub fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("valid rect")
}
/// Output A in the two-output test fixture.
pub const OUTPUT_A_FRAME: Rect = Rect::new(0, 0, 1000, 800).unwrap();

/// Output B in the two-output test fixture.
pub const OUTPUT_B_FRAME: Rect = Rect::new(1000, 0, 1000, 800).unwrap();

/// Standard card used by the app's HUD placement tests.
pub const HUD_CARD: tessera_ui::hud::NativeWindow = tessera_ui::hud::NativeWindow {
    id: 900,
    width: 400,
    height: 100,
};
pub fn hud_geometry(x: i32, y: i32) -> String {
    format!(
        "geometry:{}:{},{},{}x{}",
        HUD_CARD.id, x, y, HUD_CARD.width, HUD_CARD.height
    )
}

pub fn window(id: u64, output: OutputId, frame: Rect) -> WindowInfo {
    WindowInfo {
        window: WindowId::new(id),
        frame,
        client: frame,
        extents: Some(FrameExtents::default()),
        state: tessera_backend_test_support::ordinary(),
        membership: WorkspaceId::new(0).into(),
        output: Some(output),
    }
}

/// Builds a snapshot from its screen, active window, windows, workspaces and outputs.
pub fn snapshot_with(
    screen: Rect,
    active_window: Option<tessera_backend::WindowId>,
    windows: Vec<WindowInfo>,
    workspaces: Vec<WorkspaceId>,
    outputs: Vec<OutputInfo>,
) -> Snapshot {
    let workspace = workspaces
        .first()
        .copied()
        .unwrap_or_else(|| WorkspaceId::new(0));
    Snapshot {
        screen,
        active_window,
        windows,
        workspace,
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: (1..=workspaces.len())
            .map(|name| name.to_string())
            .collect(),
        workspace_keys: Vec::new(),
        workspaces,
        outputs,
    }
}

/// One primary output "A" of `screen` holding `windows` (the first active), over `workspaces`
/// workspaces named "1", "2", ...
pub fn single_output_snapshot(screen: Rect, windows: Vec<WindowInfo>, workspaces: u32) -> Snapshot {
    snapshot_with(
        screen,
        windows.first().map(|window| window.window),
        windows,
        (0..workspaces).map(WorkspaceId::new).collect(),
        vec![OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: SCREEN_A,
            name: "A".into(),
            connector: None,
            frame: Some(screen),
            primary: true,
            connected: true,
        }],
    )
}

pub fn snapshot() -> Snapshot {
    snapshot_with(
        rect(0, 0, 2000, 800),
        Some(tessera_backend::WindowId::new(1)),
        vec![
            window(1, SCREEN_A, rect(0, 0, 500, 800)),
            window(2, SCREEN_A, rect(500, 0, 500, 800)),
            window(3, SCREEN_B, rect(1000, 0, 1000, 800)),
        ],
        (0..3).map(WorkspaceId::new).collect(),
        vec![
            OutputInfo {
                identity: None,
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                output: SCREEN_A,
                name: "A".into(),
                connector: None,
                frame: Some(rect(0, 0, 1000, 800)),
                primary: true,
                connected: true,
            },
            OutputInfo {
                identity: None,
                physical_size: tessera_core::PhysicalSize::Unknown(
                    tessera_core::PhysicalUnknown::Unsupported,
                ),
                output: SCREEN_B,
                name: "B".into(),
                connector: None,
                frame: Some(rect(1000, 0, 1000, 800)),
                primary: false,
                connected: true,
            },
        ],
    )
}

/// The metadata of a window of application `class` (`instance`), titled `title`.
/// Window 4 off its tile, as the inventory shows it once it is read again.
pub fn inventory_with_window_four() -> Snapshot {
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 600, 600)));
    inventory
}

pub fn app_metadata(instance: &str, class: &str, title: &str) -> WindowMetadata {
    WindowMetadata {
        instance: instance.into(),
        class: class.into(),
        title: title.into(),
        ..WindowMetadata::default()
    }
}

/// An enabled workspace assignment of `id`, matching `titles`, to `workspace`.
pub fn assignment_row(id: &str, titles: &[&str], workspace: u32) -> WorkspaceAssignmentRow {
    WorkspaceAssignmentRow {
        enabled: true,
        id: id.into(),
        window_titles: titles.iter().map(|t| (*t).to_owned()).collect(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(workspace),
        ),
    }
}
