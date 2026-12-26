// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::names::Spacing;

#[test]
fn the_about_golden_covers_the_facts_the_snapshot_and_the_warnings() {
    let names = ["nothing reported", "a quiet session", "a troubled session"];
    let mut golden = String::new();
    for (name, page) in names.into_iter().zip(every_scene()) {
        writeln!(golden, "# {name}").unwrap();
        outline(&page, 0, &mut golden);
    }
    // The release bot bumps the version; the golden pins the page, not the release.
    let golden = golden.replace(env!("CARGO_PKG_VERSION"), "[version]");
    assert!(!golden.contains(env!("CARGO_PKG_VERSION")));
    insta::assert_snapshot!("about", golden);
}

#[test]
fn a_fact_the_session_reported_is_its_own_text_and_one_it_did_not_says_so() {
    let quiet = built(&reported());
    let blank = built(&model());

    let value = |page: &TreeNode, key: &str| tag_of(page, key).clone();

    let session = value(&quiet, "session");
    assert_eq!(session.kind, NodeKind::Info, "a fact is a tag, not a row");
    assert_eq!(
        session.look,
        tessera_ui::toolkit::component::Look::Tag(tessera_ui::toolkit::component::TagTone::Muted)
    );
    assert_eq!(
        session.text.as_ref().expect("a name").id,
        "ui-label-about-session"
    );
    assert_eq!(session.state, NodeState::Text("Wayland".to_owned()));

    let session = value(&blank, "session");
    assert_eq!(
        session.text.as_ref().expect("a reason").id,
        "ui-about-unknown",
        "a fact the session did not report says so instead of showing a blank"
    );
    assert_eq!(session.state, NodeState::None);
}

#[test]
fn the_identity_card_carries_the_application_icon_at_its_one_logical_size() {
    let page = built(&model());

    let card = find(&page, &page.id.keyed("card", "identity"));
    let head = identity_head(card);
    let mark = head
        .children
        .iter()
        .find(|child| child.symbol == Some(Symbol::OwnApplication))
        .expect("the identity card shows the icon of the application");
    assert_eq!(
        mark.layout.size,
        SizeRule::Metric(Measure::BrandMarkSize),
        "the mark takes the size the core names, not a number of its own"
    );
    assert!(
        mark.decorative,
        "the name of the application stands beside the mark"
    );
    assert_eq!(
        head.children.first().map(|child| child.id.clone()),
        Some(mark.id.clone()),
        "the mark leads the head, before the name of the application"
    );
}

#[test]
fn a_reported_fact_is_read_only_text_the_user_can_select() {
    let quiet = built(&reported());
    let blank = built(&model());

    let value = |page: &TreeNode, key: &str| tag_of(page, key).clone();

    let session = value(&quiet, "session");
    assert_eq!(session.kind, NodeKind::Info);
    assert_eq!(
        session.role,
        tessera_ui::toolkit::component::Role::Label,
        "a fact, not a control"
    );
    assert_eq!(session.state, NodeState::Text("Wayland".to_owned()));
    assert!(
        session.selectable,
        "the text the session reported is the user's own: they select and copy it"
    );

    let missing = value(&blank, "session");
    assert_eq!(missing.state, NodeState::None);
    assert!(
        !missing.selectable,
        "the catalog's words for a fact nobody reported are not the user's text"
    );
}

#[test]
fn a_node_hands_its_selectable_state_to_the_peer() {
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    let page = built(&reported());

    let tag = tag_of(&page, "session");
    let chips = identity_texts(find(&page, &page.id.keyed("card", "identity")))
        .id
        .child("chips");
    let resolved = ResolvedNode::of(
        tag,
        Some(chips),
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
    assert!(
        resolved.selectable,
        "the peer learns from the core that the text may be selected"
    );
    assert_eq!(
        resolved.text.as_deref(),
        Some("Wayland"),
        "the chip shows the value the session reported"
    );
    assert_eq!(
        resolved.accessible_name.as_deref(),
        Some(english().text("ui-label-about-session").as_str()),
        "the label names the value"
    );
}

/// The version line of the identity card is a line of the body.
#[test]
fn the_version_line_of_the_identity_card_is_a_line_of_the_body() {
    let page = built(&reported());
    let card = find(&page, &page.id.keyed("card", "identity"));
    let line = identity_texts(card)
        .children
        .iter()
        .find(|child| child.id.key("line") == Some("0"))
        .expect("the card has its version line");
    assert_eq!(line.layout.text, Some(Text::Body));
}

#[test]
fn the_version_line_names_the_version_and_the_license_by_catalog_words() {
    let model = model();
    let page = built(&model);

    let card = find(&page, &page.id.keyed("card", "identity"));
    let line = identity_texts(card)
        .children
        .iter()
        .find(|child| child.id.key("line") == Some("0"))
        .expect("the card has its version line")
        .text
        .as_ref()
        .expect("the version line");
    assert_eq!(line.id, "ui-about-version-line");
    let names: Vec<&str> = line.args.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["label", "version", "license"]);
    assert!(matches!(
        &line.args[2].1,
        TextArg::Text(license) if license.id == "ui-label-about-license-named"
    ));
}

#[test]
fn the_session_states_the_snapshot_and_says_what_it_did_not_report() {
    let quiet = built(&reported());
    let blank = built(&model());

    let group = group_of(&quiet, "session");
    let card = card_of(group);
    let rows: Vec<Option<&str>> = card
        .children
        .iter()
        .filter(|node| node.kind == NodeKind::ListRow)
        .map(|row| row.id.key("row"))
        .collect();
    assert_eq!(
        rows,
        [Some("layout"), Some("monitors"), Some("windows")],
        "the facts of the snapshot, in the order the page reads them"
    );
    let layout = find(card, &card.id.keyed("row", "layout"));
    assert_eq!(
        layout.children[0].text.as_ref().expect("a layout").id,
        "ui-layout-wide"
    );
    let monitors = find(card, &card.id.keyed("row", "monitors"));
    assert_eq!(
        monitors.children[0].state,
        NodeState::Text("DP-1, HDMI-1".to_owned())
    );
    let windows = find(card, &card.id.keyed("row", "windows"));
    assert_eq!(
        windows.text.as_ref().expect("a label").id,
        "ui-debug-session-row-windows"
    );
    let value = windows.children[0].text.as_ref().expect("a sentence");
    assert_eq!(value.id, "ui-debug-session-windows");
    assert_eq!(
        value.args,
        [("count", TextArg::Count(4))],
        "the page says how many windows the session has, in a sentence"
    );

    let group = group_of(&blank, "session");
    let card = card_of(group);
    let rows: Vec<Option<&str>> = card
        .children
        .iter()
        .filter(|node| node.kind == NodeKind::ListRow)
        .map(|row| row.id.key("row"))
        .collect();
    assert_eq!(
        rows,
        [Some("layout"), Some("monitors"), Some("windows")],
        "the three rows stand before the session reports anything"
    );
    for key in ["layout", "monitors", "windows"] {
        let value = find(card, &card.id.keyed("row", key)).children[0]
            .text
            .as_ref()
            .expect("a value");
        assert_eq!(
            value.id, "ui-about-unknown",
            "a row the session did not report says so instead of vanishing"
        );
    }
    let snapshot = group
        .children
        .iter()
        .find(|node| node.id == group.id.child("snapshot"))
        .expect("the state");
    assert_eq!(
        snapshot.text.as_ref().expect("the state").id,
        "ui-debug-snapshot-missing"
    );
}

#[test]
fn the_warnings_exist_only_with_something_to_say_or_a_snapshot_to_say_it_with() {
    let warnings = |page: &TreeNode| {
        page.children
            .iter()
            .find(|node| node.id == page.id.keyed("group", "warnings"))
            .cloned()
    };

    assert_eq!(
        warnings(&built(&model())),
        None,
        "no snapshot and nothing wrong: the page claims nothing"
    );

    let quiet = warnings(&built(&reported())).expect("a snapshot says there is nothing wrong");
    let lines: Vec<String> = card_of(&quiet)
        .children
        .iter()
        .map(|row| row.text.as_ref().expect("a line").id.clone())
        .collect();
    assert_eq!(lines, ["ui-debug-no-warnings"]);
}

#[test]
fn a_troubled_session_lists_its_problems_and_offers_the_way_to_the_shortcuts() {
    let page = built(&troubled());

    let card = card_of(group_of(&page, "warnings"));
    let lines: Vec<String> = card
        .children
        .iter()
        .map(|row| row.text.as_ref().expect("a title").id.clone())
        .collect();
    assert_eq!(
        lines,
        [
            "ui-debug-divergence-wrong-workspace",
            "ui-debug-workspace-index-out-of-range",
            "hud-problem-keys",
            "ui-about-warning-save-failed-title"
        ],
        "the orders that diverged first, then the conflicts, then the failure"
    );
    let conflicts = find(card, &card.id.keyed("row", "conflicts"));
    let words: Vec<&str> = conflicts
        .children
        .iter()
        .filter_map(|node| node.text.as_ref().map(|text| text.id.as_str()))
        .collect();
    assert_eq!(
        words,
        ["hud-problem-held", "ui-button-debug-open-shortcuts"],
        "the line under the title, then the way to the Shortcuts page"
    );
    let failed = find(card, &card.id.keyed("row", "save-failed"));
    assert_eq!(
        failed.children[0].state,
        NodeState::Text("read-only file system".to_owned()),
        "the reason the system gave is the words under the title"
    );
    let divergence = &card.children[0].text.as_ref().expect("a line").args;
    let named: BTreeMap<&str, String> = divergence
        .iter()
        .map(|(name, arg)| {
            (
                *name,
                match arg {
                    TextArg::Count(count) => count.to_string(),
                    TextArg::Data(data) => data.clone(),
                    TextArg::Shortcut(data) => data.clone(),
                    TextArg::Text(text) => text.id.clone(),
                    TextArg::Lines(lines) => lines
                        .iter()
                        .map(|line| line.id.clone())
                        .collect::<Vec<_>>()
                        .join("|"),
                },
            )
        })
        .collect();
    assert_eq!(named["window"], "0x00000042");
    assert_eq!(named["app"], "Firefox");
    assert_eq!(named["attempts"], "3");
    assert_eq!(
        named["expected"], "ui-workspace-name",
        "an area is named by the catalog, never by this page"
    );
}

#[test]
fn the_help_group_holds_the_four_folds_and_the_buttons_the_page_never_names_twice() {
    let page = built(&model());

    let help = find(&page, &page.id.child("help"));
    assert_eq!(
        help.text.as_ref().expect("a name").id,
        "ui-section-about-help"
    );
    let card = card_of(help);
    assert_eq!(help.children.len(), 1, "one card holds the four folds");
    let folds: Vec<NodeId> = card.children.iter().map(|fold| fold.id.clone()).collect();
    assert_eq!(
        folds,
        vec![
            card.id.child("report"),
            card.id.child("recovery"),
            card.id.child("advanced"),
            card.id.child("license"),
        ],
        "the folds of the help, in their order"
    );
    for fold in &card.children {
        let body = find(fold, &fold.id.child("body"));
        assert_eq!(body.layout.pad, Some(Spacing::ControlPadH));
    }
    let buttons: Vec<String> = nodes(help)
        .into_iter()
        .filter(|node| node.kind == NodeKind::Button)
        .map(|node| node.text.as_ref().expect("a name").id.clone())
        .collect();
    assert_eq!(
        buttons,
        [
            "ui-button-copy-debug-info",
            "ui-button-reset-layouts",
            "ui-tray-relaunch",
            "ui-tray-quit",
            "ui-button-about-view-license",
            "ui-button-about-third-party-licenses"
        ]
    );
    let ids: Vec<String> = nodes(&page)
        .iter()
        .map(|node| node.id.to_string())
        .collect();
    let mut unique = ids.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(ids.len(), unique.len(), "every node has its own id");
}

#[test]
fn the_page_stacks_its_parts_a_section_apart() {
    let page = built(&troubled());
    let parts: Vec<NodeId> = page.children.iter().map(|node| node.id.clone()).collect();
    let head = page.id.child("page-head");
    let tree = tree_of(page);

    let frames = frames_of(&tree);

    // A card or a failure strip keeps its margin outside its frame, so the gap grows by the
    // margin of each one at either side of it.
    let margin = |id: &NodeId| match tree.get(id).map(|node| node.kind) {
        Some(NodeKind::Card) if tree.get(id).is_some_and(|node| node.layout.flush) => 0,
        Some(NodeKind::Card) => CARD_MARGIN,
        Some(NodeKind::Banner) => {
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
                .banner
                .margin
        }
        _ => 0,
    };
    // The head of the page keeps its own gap under it; every other part a Section.
    let apart = |id: &NodeId| {
        let name = if *id == head {
            Spacing::Head
        } else {
            Spacing::Section
        };
        DesignValues::spacing(name)
    };
    for pair in parts.windows(2) {
        let (above, below) = (rect_of(&frames, &pair[0]), rect_of(&frames, &pair[1]));
        assert_eq!(
            below.y,
            above.y + above.height + apart(&pair[0]) + margin(&pair[0]) + margin(&pair[1]),
            "Section apart: {pair:?}"
        );
    }
}

#[test]
fn the_about_page_text_is_in_every_shipped_catalog() {
    let mut ids = BTreeMap::new();
    for scene in every_scene() {
        texts(&scene, &mut ids);
    }
    assert!(ids.contains_key("ui-about-version-line") && ids.contains_key("ui-about-unknown"));

    tessera_ui_test_support::test_support::catalog::assert_every_text_is_in_every_shipped_catalog(
        &ids,
    );
}

#[test]
fn the_page_realizes_one_peer_per_node_in_every_language() {
    for scene in every_scene() {
        let tree = tree_of(scene);
        for locale in shipped_locales() {
            let mut realizer = Realizer::new(RecordingFactory::default());

            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &Localizer::with_locale(locale),
                    Placement::Containers,
                )
                .expect("the page realizes");

            let created: Vec<(NodeId, NodeKind)> = realizer
                .factory()
                .calls()
                .into_iter()
                .filter_map(|call| match call {
                    Call::Create { id, kind, .. } => Some((id, kind)),
                    _ => None,
                })
                .collect();
            // A closed fold realizes its header and no body.
            let declared: Vec<(NodeId, NodeKind)> = tree
                .realized_nodes(false)
                .map(|node| (node.id.clone(), node.kind))
                .collect();
            assert_eq!(created, declared);
        }
    }
}

#[test]
fn the_integration_comes_before_the_session_card_when_no_window_manager_is_reached() {
    let model = unreached(offering(troubled()));
    let page = built(&model);

    let order = parts(&page);
    assert_eq!(order[0], page.id.keyed("card", "identity"));
    assert_eq!(order[1], page.id.child("health"));
    assert_eq!(
        order[2],
        integration::group_id(&page.id),
        "the install is the way out of the state the session is in, so it leads the session card"
    );
    assert_eq!(order[3], page.id.keyed("group", "session"));
}

#[test]
fn the_identity_tags_wrap_by_their_content_and_take_no_share_of_the_column() {
    // `.about .chips`: the tags flow and wrap by the width they need (the prototype's fourth
    // tag goes to a second line only where the values are wide). A `Fraction` on a child of
    // a column shares the column's height, so no share is declared.
    let page = built(&model());
    let card = find(&page, &page.id.keyed("card", "identity"));
    let texts = identity_texts(card);
    let chips = find(texts, &texts.id.child("chips"));
    assert!(chips.layout.wrap);
    assert_eq!(chips.layout.size, SizeRule::Intrinsic);
    assert_eq!(
        chips.layout.give_way,
        tessera_ui::toolkit::layout::GiveWay::Early
    );
}

/// The rows of what the system does not offer stand in a card that adds no padding to theirs, and
/// a line parts them, as the rows of the settings pages do.
#[test]
fn the_rows_of_what_the_system_does_not_offer_pad_themselves() {
    let mut lacking = model();
    for control in ["workspaces.assignments", "layouts.gaps-inner"] {
        lacking
            .general
            .unavailable
            .insert(control.to_owned(), String::new());
    }
    for model in [model(), lacking] {
        let page = built(&model);
        let card = card_of(group_of(&page, "hidden"));
        assert!(card.layout.flush && card.layout.pad.is_none());
        for (index, row) in card.children.iter().enumerate() {
            assert_eq!(row.look, tessera_ui::toolkit::component::Look::FormRow);
            assert_eq!(row.layout.divider, index > 0, "{}", row.id);
            assert_eq!(
                row.layout.size,
                tessera_ui::toolkit::layout::LayoutSpec::of(NodeKind::ListRow).size
            );
        }
    }
}
