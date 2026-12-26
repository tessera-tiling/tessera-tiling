// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_application_page_matches_the_golden() {
    insta::assert_snapshot!(
        "application",
        outlined(&settings_page(SectionId::Application))
    );
}

#[test]
fn the_spacing_page_matches_the_golden() {
    let tree = settings_page(SectionId::Spacing);
    let mut outline = outlined(&tree);
    for (id, group, side) in [
        ("tiling.gap", "ui-section-spacing-between-windows", None),
        (
            "spacing.padding-top",
            "ui-section-spacing-screen-edges",
            Some("top-right"),
        ),
        (
            "spacing.padding-right",
            "ui-section-spacing-screen-edges",
            Some("top-right"),
        ),
        (
            "spacing.padding-bottom",
            "ui-section-spacing-screen-edges",
            Some("bottom-left"),
        ),
        (
            "spacing.padding-left",
            "ui-section-spacing-screen-edges",
            Some("bottom-left"),
        ),
    ] {
        let card = content()
            .keyed("page", "spacing")
            .keyed("group", group)
            .child("card");
        let control = if let Some(side) = side {
            card.keyed("row", "padding-each-side")
                .keyed("group", "padding-sides")
                .keyed("group", side)
                .keyed("row", id)
                .child("control")
        } else {
            card.keyed("row", id).child("control")
        };
        let NodeState::Number(number) = &node(&tree, &control).state else {
            panic!("{id} is a number");
        };
        let bounds = tessera_ui::preferences::edit::slider_bounds(id)
            .unwrap_or_else(|| panic!("{id} has core bounds"));
        assert_eq!((number.low, number.high), bounds, "{id}");
        outline = outline.replace(
            &format!("low: {}, high: {}", bounds.0, bounds.1),
            "low: <core>, high: <core>",
        );
    }
    insta::assert_snapshot!("spacing", outline);
}

#[test]
fn the_mouse_page_matches_the_golden() {
    insta::assert_snapshot!("mouse", outlined(&settings_page(SectionId::Mouse)));
}

#[test]
fn the_integration_group_matches_the_golden() {
    let page = content().keyed("page", "about");
    let group = integration::group(&page, &strip(IntegrationState::Outdated))
        .expect("the session offers an integration");
    let tree = Tree::new(group).expect("the group ids are unique and nested");
    insta::assert_snapshot!("integration-group", outlined(&tree));
}

#[test]
fn the_about_integration_rows_pad_and_rule_like_the_session_rows() {
    use tessera_ui::preferences::AboutState;
    use tessera_ui::preferences::pages::about::page;
    use tessera_ui::toolkit::component::Look;
    let model = model();
    let state = AboutState::new(model.clone(), localizer());
    let tree = Tree::new(page(&content(), &state, &model)).expect("the page ids are unique");
    let id = content().keyed("page", "about");
    let rows_of = |id: &NodeId| {
        tree.get(id)
            .expect("the card is on the page")
            .children
            .clone()
    };
    let session = rows_of(&id.keyed("group", "session").child("card"));
    let integration = rows_of(&integration::group_id(&id).child("card"));
    assert!(integration.len() > 1);
    for (rows, label) in [(&session, "session"), (&integration, "integration")] {
        for (index, row) in rows.iter().enumerate() {
            assert_eq!(row.look, Look::FormRow, "{label} row {index} pads itself");
            assert_eq!(row.layout.divider, index > 0, "{label} row {index} rule");
        }
    }
}

#[test]
fn every_node_of_every_page_has_a_frame() {
    for section in [SectionId::Application, SectionId::Spacing, SectionId::Mouse] {
        let tree = settings_page(section);
        let frames = frames_of(&tree);
        // The body of a closed fold is not laid out: only its header has a frame.
        let closed: Vec<_> = tree
            .nodes()
            .filter(|node| {
                node.kind == tessera_ui::toolkit::component::NodeKind::Fold
                    && node.state != tessera_ui::toolkit::component::NodeState::Checked(true)
            })
            .map(|node| node.id.clone())
            .collect();
        for node in tree.nodes().filter(|node| {
            !closed
                .iter()
                .any(|fold| node.id != *fold && node.id.is_under(fold))
        }) {
            assert!(
                frames.iter().any(|frame| frame.id == node.id),
                "{:?} leaves {node:?} with no frame",
                section
            );
        }
    }
}

#[test]
fn the_spacing_preview_is_the_first_thing_on_the_spacing_page_under_its_head() {
    let tree = settings_page(SectionId::Spacing);
    let page = node(&tree, &spacing::page_id(&content()));
    let first = &page.children[1];
    assert_eq!(
        first.id,
        spacing::page_id(&content()).child("spacing-preview"),
        "the picture of the spacing leads the page"
    );
    assert_eq!(first.kind, NodeKind::Preview);
}

/// The picture of the spacing carries the layout in use with its main pane, the margins, the
/// gap and the menu bar the session has: the core reads them from the settings and declares
/// them on the node, so no library reads the session for them.
#[test]
fn the_spacing_preview_carries_the_values_the_user_set() {
    let mut model = model();
    model.general.window_margins = true;
    model.general.window_margin_size = 16;
    model.general.ignore_menu_bar = true;
    model.selected_layout = tessera_core::layout::LayoutId::Wide;
    model.main_pane_count = 2;
    model.main_pane_ratio_percent = 70;
    let (state, _) = state_of(&model, SectionId::Spacing);
    let page = node(state.tree(), &spacing::page_id(&content()));
    assert_eq!(
        page.children[1].preview.as_ref().map(|frame| frame.spacing),
        Some(Some(PreviewSpacing {
            layout: tessera_core::layout::LayoutId::Wide,
            main_pane_count: 2,
            main_pane_ratio_percent: 70,
            gap: Some(16),
            margins: model.general.screen_padding,
            menu_bar: false,
            highlight: None,
        })),
        "the picture carries what the user set"
    );
}

#[test]
fn the_spacing_page_swaps_the_distance_for_the_fields_the_switch_names() {
    let model = model();
    let (mut state, _) = state_of(&model, SectionId::Spacing);
    let group = spacing::page_id(&content()).keyed("group", "ui-section-spacing-screen-edges");
    // The four fields sit in two pairs under the group of the sides; the one distance sits in
    // the card.
    let row = |key: &str| match key {
        "spacing.padding-top" => group
            .child("card")
            .keyed("row", "padding-each-side")
            .keyed("group", "padding-sides")
            .keyed("group", "top-right")
            .keyed("row", key),
        _ => group.child("card").keyed("row", key),
    };

    assert!(state.sides(), "the saved values differ, so the fields show");
    let tree = state.tree().clone();
    assert!(tree.get(&row("spacing.padding-top")).is_some());
    assert!(tree.get(&row(ControlId::TilingPadding.id())).is_none());

    state.on_event(&spacing::sides_id(&content()), Edit::Toggle(false));
    assert!(!state.sides());
    let tree = state.tree().clone();
    assert!(
        tree.get(&row(ControlId::TilingPadding.id())).is_some(),
        "one distance replaces the fields"
    );
    assert!(tree.get(&row("spacing.padding-top")).is_none());
}

#[test]
fn turning_the_sides_off_makes_the_four_sides_the_distance_that_holds() {
    let model = model();
    let (mut state, asked) = state_of(&model, SectionId::Spacing);
    let top = model.general.screen_padding.top;

    state.on_event(&spacing::sides_id(&content()), Edit::Toggle(false));

    assert_eq!(
        asked.borrow().as_slice(),
        [PreferencesChange::SetPadding(top)],
        "the distance that holds becomes the four sides"
    );
    assert_eq!(
        node(state.tree(), &spacing::sides_id(&content())).state,
        NodeState::Checked(false),
        "the switch shows off"
    );
}

#[test]
fn a_refused_padding_keeps_the_sides_on_and_comes_back_with_the_revert() {
    let model = model();
    let (mut state, _asked) = state_refusing(&model, SectionId::Spacing, true);
    let switch = spacing::sides_id(&content());
    assert!(state.sides(), "the saved values differ, so the fields show");

    let effects = state.on_event(&switch, Edit::Toggle(false));

    assert!(effects.iter().any(|effect| matches!(
        effect,
        PageEffect::RefreshControl(node) if node == &switch
    )));
    assert_eq!(
        state.refusals(),
        [ChangeFailure::Rejected(
            "error-ui-preferences-mcp-tools-empty".to_owned()
        )]
    );
    assert_eq!(
        node(state.tree(), &switch).state,
        NodeState::Checked(true),
        "the switch shows on"
    );
}

#[test]
fn the_mcp_strip_reports_what_the_listener_does() {
    let mut model = model();
    assert!(model.general.mcp_switch_on());
    let on = McpSectionState::of(&model.general);
    assert!(on.on);
    assert_eq!(on.title, tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_ON);
    assert_eq!(
        on.detail,
        tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_CONTROL
    );

    model.general.mcp_listener = McpListenerState::Failed;
    let failed = McpSectionState::of(&model.general);
    assert!(!failed.on, "the listener could not come up");
    assert_eq!(
        failed.title,
        tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_FAILED
    );
    assert_eq!(
        failed.detail,
        tessera_i18n::ids::UI_PREFERENCES_MCP_OFF_HINT
    );

    model.general.mcp_listener = McpListenerState::Unsupported;
    let unsupported = McpSectionState::of(&model.general);
    assert!(!unsupported.on, "unsupported cannot be running");
    assert_eq!(
        unsupported.title,
        tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_UNSUPPORTED
    );
    assert_eq!(
        unsupported.detail,
        tessera_i18n::ids::UI_PREFERENCES_MCP_OFF_HINT
    );
    assert_eq!(
        McpListenerState::Unsupported.status_message_id(),
        Some(tessera_i18n::ids::UI_PREFERENCES_MCP_STATUS_UNSUPPORTED)
    );
}

#[test]
fn the_tools_are_grouped_by_what_they_do() {
    let model = model();
    let groups = McpSectionState::tool_groups(&model.general);
    let names: Vec<(&str, Vec<&str>)> = groups
        .iter()
        .map(|(group, tools)| {
            (
                group.as_str(),
                tools.iter().map(|tool| tool.name.as_str()).collect(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("ui-preferences-mcp-tools-read", vec!["list_windows"]),
            ("ui-preferences-mcp-tools-control", vec!["move_window"]),
        ]
    );
}

#[test]
fn the_modes_are_the_two_the_page_offers() {
    assert_eq!(
        McpSectionState::modes(),
        [McpMode::ReadOnly, McpMode::Control]
    );
}
