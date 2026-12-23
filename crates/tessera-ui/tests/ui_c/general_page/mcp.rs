// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules of the MCP model the AI agents page draws: the tools the mode offers, the tools
//! scope edit. The Pro extension describes each tool.

use tessera_i18n::Localizer;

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

#[test]
fn the_tools_scope_radio_sends_an_empty_list_for_every_tool_and_never_an_empty_chosen_list() {
    use tessera_ui::preferences::edit::{Edit, change_for, choices};
    use tessera_ui::preferences::{
        McpToolRow, McpToolSelection, PreferencesChange, PreferencesModel,
    };

    let localizer = Localizer::with_locale("en");
    let id = "application.mcp-tools-scope";
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.general.mcp_enabled = true;
    model.general.mcp_mode = tessera_settings::McpMode::Control;
    model.general.mcp_tools = vec![
        McpToolRow {
            name: "list_windows".into(),
            mutates: false,
        },
        McpToolRow {
            name: "focus_window".into(),
            mutates: true,
        },
    ];
    assert_eq!(
        choices(id, &model, &localizer),
        [
            localizer.text("ui-preferences-mcp-tools-all"),
            localizer.text("ui-preferences-mcp-tools-chosen")
        ]
    );
    let names = vec!["list_windows".to_owned(), "focus_window".to_owned()];
    // From "every tool", "only mine" starts from everything the mode offers.
    assert_eq!(
        change_for(id, Edit::Choice(1), &model, &localizer),
        Some(Ok(PreferencesChange::SetMcpAllowedTools(names)))
    );
    // From a chosen list, "only mine" keeps it; "every tool" clears it.
    model.general.mcp_allowed_tools = vec!["list_windows".into()].into();
    assert_eq!(
        change_for(id, Edit::Choice(1), &model, &localizer),
        Some(Ok(PreferencesChange::SetMcpAllowedTools(vec![
            "list_windows".to_owned()
        ])))
    );
    assert_eq!(
        change_for(id, Edit::Choice(0), &model, &localizer),
        Some(Ok(PreferencesChange::SetMcpAllowedTools(Vec::new())))
    );
    // No tool to choose: the refusal says to keep one ticked, nothing is sent.
    model.general.mcp_allowed_tools = McpToolSelection::All;
    model.general.mcp_tools.clear();
    assert!(matches!(
        change_for(id, Edit::Choice(1), &model, &localizer),
        Some(Err(_))
    ));
}
