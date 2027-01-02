// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules of the MCP model the AI agents page draws: the tools the mode offers, the tools
//! scope edit. The Pro extension describes each tool.

#[test]
fn the_allowed_tools_follow_the_mode_and_are_never_saved_empty() {
    use tessera_ui::preferences::{GeneralPaneModel, McpToolRow, McpToolSelection};
    let mut general = GeneralPaneModel {
        mcp_tools: vec![
            McpToolRow {
                name: "list_windows".into(),
                mutates: false,
            },
            McpToolRow {
                name: "focus_window".into(),
                mutates: true,
            },
        ],
        ..GeneralPaneModel::default()
    };
    general.mcp_mode = tessera_settings::McpMode::ReadOnly;
    assert_eq!(general.mcp_tools_offered().len(), 1);
    general.mcp_mode = tessera_settings::McpMode::Control;
    assert_eq!(general.mcp_tools_offered().len(), 2);

    assert!(
        general.mcp_allows_every_tool(),
        "an empty saved list means every tool"
    );
    assert_eq!(general.mcp_allowed_tools, McpToolSelection::All);
    general.mcp_allowed_tools = McpToolSelection::Selected(Vec::new());
    assert!(!general.mcp_allows_every_tool());
    assert!(!general.mcp_tool_is_allowed("list_windows"));
    general.mcp_allowed_tools = McpToolSelection::All;
    assert_eq!(
        general.mcp_allowed_with("focus_window", false),
        Some(vec!["list_windows".to_owned()])
    );

    general.mcp_allowed_tools = vec!["list_windows".into()].into();
    assert!(!general.mcp_allows_every_tool());
    assert_eq!(
        general.mcp_allowed_with("list_windows", false),
        None,
        "the last tool stays"
    );
    let both = Some(vec!["list_windows".to_owned(), "focus_window".to_owned()]);
    assert_eq!(general.mcp_allowed_with("focus_window", true), both);
    general.mcp_allowed_tools = both.clone().unwrap().into();
    assert_eq!(
        general.mcp_allowed_with("focus_window", true),
        both,
        "ticking twice adds once"
    );
}
