// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences model of a Mac session, as `tessera-app` wires it, for previews and tests.

use tessera_i18n::Localizer;

use crate::preferences::{
    BackendFacts, McpToolRow, PreferencesModel, SessionKind, WindowManagerId,
};
use crate::view_model::UiModel;
use crate::{Design, Platform};

/// The model a Mac session renders: the backend facts, the two monitors with their sizes, the
/// controls the window system leaves out, and the MCP tools. The Spaces are not enumerable, so
/// there are no workspace rows and moving a window targets a monitor.
pub fn macos_preferences_model(localizer: &Localizer) -> PreferencesModel {
    let mut model = UiModel::for_locale(localizer.locale()).preferences;
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.drawn = crate::toolkit::drawn::DrawnValues::for_design(Design::MacOs);
    // The model leaves the session unreported (the adapter fills in the system's own line)
    // and the backend reports the window server.
    model.about.session = SessionKind::Unreported;
    model.about.window_manager = WindowManagerId::MacosWindowServer;
    model.debug.backend = Some(BackendFacts {
        id: "macos".to_owned(),
        experimental: false,
        capabilities: vec![
            ("move_resize_window".to_owned(), "native"),
            ("focus_window".to_owned(), "native"),
            BackendFacts::mouse_resize_capability(true),
            (crate::preferences::NATIVE_DRAG_TILING.to_owned(), "native"),
        ],
    });
    model.outputs = vec![
        "Built-in Retina Display".to_owned(),
        "DELL U2723QE".to_owned(),
    ];
    model.monitor_move_targets = vec![
        (1, "Built-in Retina Display".to_owned()),
        (2, "DELL U2723QE".to_owned()),
    ];
    model.monitor_sizes = [(1, (1512, 944)), (2, (2560, 1415))].into();
    model.focused_output = Some(1);
    super::platform_session::apply_platform_session(&mut model, localizer, Platform::MacOs);
    // macOS asks the user for the notifications; the system has not asked yet.
    model.general.notification_access = crate::notification::NotificationAccess::NotDetermined;
    model.general.mcp_tools = mcp_tool_rows();
    model
}

/// Sample rows for standalone previews. Keep a long list to exercise scrolling.
pub const SAMPLE_MCP_TOOLS: [(&str, bool); 40] = [
    ("get_tiling_state", false),
    ("list_windows", false),
    ("list_workspaces", false),
    ("list_outputs", false),
    ("get_active_window", false),
    ("get_capabilities", false),
    ("get_reconciliation", false),
    ("select_layout", true),
    ("select_custom_layout", true),
    ("cycle_layout", true),
    ("set_main_ratio", true),
    ("adjust_main_pane", true),
    ("focus_direction", true),
    ("swap_direction", true),
    ("focus_main", true),
    ("swap_main", true),
    ("swap_windows", true),
    ("move_window_to_output", true),
    ("throw_focused_to_workspace", true),
    ("set_tiling", true),
    ("focus_window", true),
    ("set_window_floating", true),
    ("set_window_sticky", true),
    ("move_window_to_workspace", true),
    ("restore_last_arrangement", true),
    ("assign_scratchpad", true),
    ("toggle_scratchpad", true),
    ("toggle_zoom_focused", true),
    ("focus_previous_window", true),
    ("select_previous_workspace", true),
    ("toggle_presentation_mode", true),
    ("list_presets", false),
    ("save_preset", true),
    ("apply_preset", true),
    ("equalize_splits", true),
    ("flip_bsp_split", true),
    ("set_main_pane_count", true),
    ("focus_same_app", true),
    ("save_focused_window_rule", true),
    ("apply_batch", true),
];

/// [`SAMPLE_MCP_TOOLS`] as the preferences rows that list them.
pub fn mcp_tool_rows() -> Vec<McpToolRow> {
    SAMPLE_MCP_TOOLS
        .iter()
        .map(|&(name, mutates)| McpToolRow {
            name: name.to_owned(),
            mutates,
        })
        .collect()
}
