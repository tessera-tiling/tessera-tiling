// SPDX-License-Identifier: GPL-3.0-or-later
//! What the AI agents page names of the MCP listener: the modes it offers and the tools the
//! mode lets the agent see, grouped by what they do. Every library reads these from the core.

use tessera_settings::McpMode;
use tessera_ui::preferences::{GeneralPaneModel, McpToolRow};
use tessera_ui::view_model::McpSectionState;

fn general(mode: McpMode) -> GeneralPaneModel {
    let tool = |name: &str, mutates| McpToolRow {
        name: name.to_owned(),
        mutates,
    };
    GeneralPaneModel {
        mcp_mode: mode,
        mcp_tools: vec![
            tool("move_window", true),
            tool("list_windows", false),
            tool("focus_window", true),
            tool("list_monitors", false),
        ],
        ..GeneralPaneModel::default()
    }
}

fn names(general: &GeneralPaneModel) -> Vec<String> {
    McpSectionState::tool_groups(general)
        .into_iter()
        .map(|(group, tools)| {
            let tools: Vec<_> = tools.into_iter().map(|tool| tool.name).collect();
            format!("{}: {}", group.as_str(), tools.join(" "))
        })
        .collect()
}

#[test]
fn the_mcp_section_names_its_modes_and_tool_groups() {
    assert_eq!(
        McpSectionState::modes(),
        [McpMode::ReadOnly, McpMode::Control],
        "two modes, the safe one first"
    );

    assert_eq!(
        names(&general(McpMode::Control)),
        [
            "ui-preferences-mcp-tools-read: list_windows list_monitors",
            "ui-preferences-mcp-tools-control: move_window focus_window",
        ],
        "the read tools lead, each group in the order the server lists its tools"
    );
    assert_eq!(
        names(&general(McpMode::ReadOnly)),
        ["ui-preferences-mcp-tools-read: list_windows list_monitors"],
        "read-only offers no control group, not an empty one"
    );
    let none = GeneralPaneModel {
        mcp_tools: Vec::new(),
        ..general(McpMode::Control)
    };
    assert!(
        names(&none).is_empty(),
        "a group with no tool is never listed"
    );
}
