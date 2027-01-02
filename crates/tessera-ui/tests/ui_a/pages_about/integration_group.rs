// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_integration_follows_the_session_card_when_a_window_manager_is_reached() {
    let model = offering(troubled());
    assert!(model.debug.window_manager_reachable());
    let page = built(&model);

    let session = at(&page, &page.id.keyed("group", "session"));
    let group = at(&page, &integration::group_id(&page.id));
    assert_eq!(
        group,
        session + 1,
        "the integration follows the Session group"
    );
}

#[test]
fn a_session_that_offers_no_integration_has_no_group_in_either_order() {
    for model in [troubled(), unreached(troubled())] {
        let page = built(&model);
        let group = integration::group_id(&page.id);
        assert!(
            nodes(&page).iter().all(|node| node.id != group),
            "nothing is offered, so nothing is drawn"
        );
    }
}

/// Before the next login the group asks for it. Files that had their login and do not answer are off.
#[test]
fn the_group_asks_for_a_login_only_while_one_is_missing() {
    for (state, text, turns_on) in [
        (
            IntegrationState::NextLogin,
            tessera_i18n::ids::UI_INTEGRATION_RESULT_INSTALLED,
            false,
        ),
        (
            IntegrationState::Installed,
            tessera_i18n::ids::UI_INTEGRATION_STATE_INSTALLED,
            true,
        ),
    ] {
        let mut model = unreached(troubled());
        model.debug.integration = Some(IntegrationHandle::new(Arc::new(Probe(state))));
        let page = built(&model);
        let group = find(&page, &integration::group_id(&page.id));
        let card = card_of(group);
        let line = find(card, &card.id.child("state"));
        assert_eq!(line.text.as_ref().unwrap().id, text.as_str());
        let install = integration::action_id(&page.id, IntegrationAction::Install);
        assert_eq!(nodes(group).iter().any(|node| node.id == install), turns_on);
    }
}

/// What the group tells the user, whatever draws it: the words and state of each node that has
/// words, and the id of each button under the group. The About card wraps the rows an embedding page lays flat.
fn consent_flow(group: &TreeNode) -> Vec<String> {
    nodes(group)
        .into_iter()
        .filter(|node| node.text.is_some() || node.kind == NodeKind::Button)
        .map(|node| {
            let group_id = group.id.to_string();
            let button =
                (node.kind == NodeKind::Button).then(|| node.id.to_string().replace(&group_id, ""));
            format!(
                "{:?} {:?} {:?} {}",
                button,
                node.text.as_ref().map(|text| text.id.clone()),
                node.state,
                node.enabled
            )
        })
        .collect()
}

#[test]
fn the_about_group_shows_the_consent_flow_any_page_embeds() {
    let model = offering(troubled());
    let mut state = about(&model);
    let tree = page(&content(), &state, &model);
    let group = find(&tree, &integration::group_id(&tree.id));
    let embedded = integration::group(&content().keyed("page", "embedding"), &state.integration())
        .expect("the session offers an integration");
    assert_eq!(
        consent_flow(group),
        consent_flow(&embedded),
        "the same group another page embeds"
    );

    // A change that runs turns the buttons of the group off, and the group says so the same
    // way an embedding page says it.
    state.integration_started();
    let tree = page(&content(), &state, &model);
    let group = find(&tree, &integration::group_id(&tree.id));
    let button = integration::action_id(&tree.id, IntegrationAction::Install);
    assert!(
        !find(group, &button).enabled,
        "a running change offers nothing"
    );
    let embedded = integration::group(&content().keyed("page", "embedding"), &state.integration())
        .expect("the session offers an integration");
    assert_eq!(consent_flow(group), consent_flow(&embedded));

    state.integration_finished(
        IntegrationAction::Remove,
        &Ok(IntegrationOutcome::Removed {
            cleanup_failures: Vec::new(),
        }),
    );
    let tree = page(&content(), &state, &model);
    let group = find(&tree, &integration::group_id(&tree.id));
    assert!(find(group, &button).enabled, "the buttons are back");
}

#[test]
fn the_page_states_what_this_system_does_not_offer() {
    let page = built(&model());

    let group = group_of(&page, "hidden");
    assert_eq!(
        group.children[0].text.as_ref().expect("a name").id,
        "ui-about-hidden-title"
    );
    assert_eq!(
        group.children[1].text.as_ref().expect("the hint").id,
        "ui-about-hidden-hint",
        "the hint stands under the heading, over the card"
    );
    assert_eq!(
        group.children[1].code.as_deref(),
        Some("tessera --debug-info"),
        "the command in the hint is set in the fixed-width font"
    );
    let card = card_of(group);
    let none = find(card, &card.id.child("none"));
    // One line on a horizontal row: it stands in the middle of the row, not at its top.
    assert_eq!(
        (none.layout.axis, none.layout.align),
        (Axis::Horizontal, tessera_ui::toolkit::layout::Align::Center)
    );
    assert_eq!(none.kind, NodeKind::ListRow);
    assert_eq!(
        none.children[0].text.as_ref().expect("a name").id,
        "ui-about-hidden-none",
        "a system that offers everything says so in one row of the card"
    );

    // A capability the system does not offer is a row of its own: its name over the reason.
    let mut model = model();
    model
        .general
        .unavailable
        .insert("workspaces.assignments".to_owned(), String::new());
    let page = built(&model);
    let card = card_of(group_of(&page, "hidden"));
    let row = find(card, &card.id.keyed("row", "0"));
    assert_eq!(row.kind, NodeKind::ListRow);
    assert_eq!(
        row.layout.axis,
        Axis::Vertical,
        "the reason sits under the name"
    );
    let localizer = english();
    let stated = |key: &'static str| find(row, &row.id.child(key));
    assert_eq!(
        stated("title").state,
        NodeState::Text(localizer.text("ui-about-cap-areas"))
    );
    assert_eq!(stated("title").layout.weight, Weight::Medium);
    assert_eq!(stated("reason").kind, NodeKind::Note);
    assert_eq!(
        stated("reason").state,
        NodeState::Text(localizer.text("ui-about-hidden-reason-generic"))
    );
}

#[test]
fn the_advanced_log_switch_states_the_setting_and_names_its_control() {
    let mut model = model();
    model.debug.debug_layout_info = true;
    let page = built(&model);

    let help = find(&page, &page.id.child("help"));
    let card = card_of(help);
    let advanced = find(card, &card.id.child("advanced"));
    let control = nodes(advanced)
        .into_iter()
        .find(|node| node.kind == NodeKind::Switch)
        .expect("the switch of the advanced log");
    assert_eq!(control.state, NodeState::Checked(true));
    assert_eq!(
        control.id.key("control"),
        Some(tessera_ui::preferences::edit::ControlId::DebugShowInfo.id()),
        "the node names the setting, so the peer sends the change it stands for"
    );
    assert_eq!(
        control.text.as_ref().expect("a name").id,
        "ui-label-show-debug-info"
    );
}

#[test]
fn every_button_of_the_page_asks_for_one_action_and_nothing_else_does() {
    let asked = |model: &PreferencesModel| {
        let page = built(model);
        let actions: Vec<about::Action> = nodes(&page)
            .iter()
            .filter_map(|node| {
                let action = about::action_of(&page.id, &node.id);
                if node.kind == NodeKind::Button {
                    assert!(
                        action.is_some(),
                        "the button {:?} asks for an action",
                        node.id
                    );
                } else {
                    assert_eq!(action, None, "{:?} is no button of the page", node.id);
                }
                action
            })
            .collect();
        actions
    };

    assert_eq!(
        asked(&model()),
        [
            about::Action::Copy,
            about::Action::Refresh,
            about::Action::CopyReport,
            about::Action::ResetLayouts,
            about::Action::Relaunch,
            about::Action::Quit,
            about::Action::ViewLicense,
            about::Action::ThirdPartyLicenses,
        ],
        "the buttons of the page, in the order the page lists them"
    );

    let with_warnings = asked(&troubled());
    assert!(
        with_warnings.contains(&about::Action::OpenShortcuts),
        "the way to the Shortcuts page is a button of the warnings"
    );
    assert!(
        asked(&offering(troubled())).contains(&about::Action::Install),
        "the install of the integration is a button of the group"
    );
}

#[test]
fn a_press_on_the_integration_asks_for_the_consent_question_and_nothing_runs_before_it() {
    let model = offering(troubled());
    let mut state = about(&model);
    let tree = page(&content(), &state, &model);
    let button = integration::action_id(&tree.id, IntegrationAction::Install);

    let request = state
        .on_event(&tree.id, &button, Edit::Press)
        .expect("the press asks the window for the consent question");
    let SettingsRequest::Consent { action, status } = request else {
        panic!("the press asks for the consent question, not another section");
    };
    assert_eq!(action, IntegrationAction::Install);
    assert_eq!(
        status.state,
        IntegrationState::Absent,
        "the question names the state the session reported"
    );
    assert!(
        !state.integration_running(),
        "nothing runs before the reader says yes"
    );

    // The reader says yes: the change runs, and the buttons of the group are off.
    let job = state
        .consent_answered(true)
        .expect("the confirmed change runs");
    assert!(state.integration_running());
    let tree = page(&content(), &state, &model);
    let group = find(&tree, &integration::group_id(&tree.id));
    assert!(
        !find(group, &button).enabled,
        "a running change offers nothing"
    );
    drop(job);

    state.integration_finished(
        IntegrationAction::Install,
        &Err(IntegrationError {
            fault: tessera_ui::integration::IntegrationFault::Interrupted,
            detail: String::new(),
        }),
    );
    assert!(!state.integration_running());
    let tree = page(&content(), &state, &model);
    let group = find(&tree, &integration::group_id(&tree.id));
    let note = find(group, &integration::result_id(&tree.id));
    assert_eq!(note.level, tessera_ui::toolkit::component::Level::Failure);
    let card = find(group, &group.id.child("card"));
    assert!(
        card.children.iter().all(|child| child.id != note.id),
        "the note stands under the card, with the buttons"
    );
}

#[test]
fn the_report_to_share_carries_the_technical_report() {
    let model = reported();
    let state = about(&model);
    let page = page(&content(), &state, &model);

    let help = find(&page, &page.id.child("help"));
    let card = card_of(help);
    let report = find(card, &card.id.child("report"));
    let body = find(report, &report.id.child("body"));
    let text = find(body, &body.id.child("text"));
    assert_eq!(
        text.state,
        NodeState::Text(state.report()),
        "the report of the session, as the page shows it"
    );
}

#[test]
fn every_group_of_the_page_is_headed_at_the_second_level() {
    use tessera_ui::toolkit::component::HeadingLevel;
    let page = built(&troubled());
    for key in ["session", "hidden", "warnings"] {
        let group = group_of(&page, key);
        let heading = find(group, &group.id.child("heading"));
        assert_eq!(heading.heading, Some(HeadingLevel::Two), "{}", heading.id);
        assert_eq!(
            group.text, None,
            "{}: the heading is the child, not the group",
            group.id
        );
    }
    let help = find(&page, &page.id.child("help"));
    assert_eq!(help.heading, Some(HeadingLevel::Two), "{}", help.id);
}

#[test]
fn the_conflicts_are_a_title_with_its_line_and_the_way_to_the_shortcuts() {
    let page = built(&troubled());
    let card = card_of(group_of(&page, "warnings"));
    let row = find(card, &card.id.keyed("row", "conflicts"));
    assert_eq!(row.kind, NodeKind::ListRow);
    let title = row.text.as_ref().expect("the title of the row");
    assert_eq!(title.id, "hud-problem-keys");
    assert_eq!(title.args, [("count", TextArg::Count(1))]);
    let line = find(row, &row.id.child("description"));
    assert_eq!(line.kind, NodeKind::Note);
    assert_eq!(line.text.as_ref().expect("a line").id, "hud-problem-held");
    assert!(
        nodes(row).iter().all(|node| node.heading.is_none()),
        "the count is in the row's own face, not a heading"
    );
}

#[test]
fn a_node_hands_its_heading_level_to_the_peer() {
    use tessera_ui::toolkit::component::HeadingLevel;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    let page = built(&troubled());
    let help = find(&page, &page.id.child("help"));
    let resolved = ResolvedNode::of(
        help,
        Some(page.id.clone()),
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 100,
            height: 20,
        }),
        &english(),
        Rc::new(DrawnValues::DEFAULT),
    );
    assert_eq!(resolved.heading, Some(HeadingLevel::Two));
}
