// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::SectionId::{
    self, About, Application, Layouts, Mouse, Rules, Session, Shortcuts, Spacing,
};
use tessera_ui::preferences::page_composition as composition;
use tessera_ui::toolkit::{
    component::{NodeKind, Tree, TreeNode},
    id::{NodeId, Surface},
};

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

#[test]
fn reopening_uses_memory_before_reading_the_snapshot() {
    let fallback = || panic!("an existing selection does not need a snapshot");
    assert_eq!(
        composition::opening_page(true, None, || Some(Mouse), fallback),
        None
    );
    assert_eq!(
        composition::opening_page(true, Some("rules"), || Some(Mouse), fallback),
        Some("rules")
    );
    assert_eq!(
        composition::opening_page(false, Some("rules"), || panic!("explicit page"), fallback),
        Some("rules")
    );
    assert_eq!(
        composition::opening_page(false, None, || Some(Mouse), fallback),
        Some("mouse")
    );
    assert_eq!(
        composition::opening_page(false, None, || None, || Spacing),
        Some("spacing")
    );
}

#[test]
fn page_layers_follow_the_section_and_the_dialog_owner() {
    let window = window();
    let content = window.child("content");
    let dialog = TreeNode::new(window.child("question"), NodeKind::Group);
    for &section in SectionId::all() {
        assert_eq!(
            composition::page_miniatures(section),
            matches!(section, Application | Mouse | Session | Spacing)
        );
        assert_eq!(
            composition::floating_scroller(section),
            matches!(section, Session | Rules | Shortcuts)
        );
        assert_eq!(
            composition::separate_floating_tree(section),
            section == Session
        );
        let page = content.keyed("page", section.id());
        let tree = || Tree::of(TreeNode::new(page.clone(), NodeKind::Page));
        let mounted = composition::with_page_dialog(section, tree(), None, &window, &content);
        assert_eq!(
            mounted.root().id,
            if matches!(section, Session | About | Shortcuts) {
                &page
            } else {
                &window
            }
            .clone()
        );
        let mounted =
            composition::with_page_dialog(section, tree(), Some(&dialog), &window, &content);
        assert_eq!(mounted.root().id, window);
        assert_eq!(mounted.root().children[1].id, dialog.id);
    }
    let page = content.keyed("page", Session.id());
    let selection = page.child("selection");
    let toast = page.keyed("toast", "moved");
    let other = page.keyed("toast", "failed");
    let tree = Tree::of(TreeNode::new(page.clone(), NodeKind::Page).with_children(
        [&selection, &other, &toast].map(|id| TreeNode::new(id.clone(), NodeKind::Group)),
    ));
    let (body, floating) = composition::split_page_float(&tree);
    assert_eq!(
        body.root()
            .children
            .iter()
            .map(|node| &node.id)
            .collect::<Vec<_>>(),
        [&other]
    );
    assert_eq!(
        floating
            .root()
            .children
            .iter()
            .map(|node| &node.id)
            .collect::<Vec<_>>(),
        [&selection, &toast]
    );
}

#[test]
fn rich_panels_cover_the_restart_notice_and_only_replace_their_own_rows() {
    assert!(!composition::panel_keeps_row_model("about"));
    assert!(!composition::panel_keeps_row_model("layouts"));
    assert!(composition::panel_keeps_row_model("shortcuts"));
    assert!(composition::panel_keeps_row_model(
        composition::panel_back_role()
    ));
    assert_eq!(composition::panel_back_role(), "");
    assert!(composition::panel_offers_open(false, false, true));
    assert!(!composition::panel_offers_open(true, false, true));
    assert!(!composition::panel_offers_open(false, true, true));
    assert!(!composition::panel_offers_open(false, false, false));
    assert!(composition::panel_shows_restart(false, true));
    assert!(!composition::panel_shows_restart(true, true));
    assert!(!composition::panel_shows_restart(false, false));
    assert!(composition::page_cards(true, false));
    assert!(composition::page_cards(false, true));
    assert!(!composition::page_cards(false, false));
}

#[test]
fn panel_overlays_and_filtered_rows_keep_their_places_after_switching() {
    let page = window().child("content").keyed("page", Layouts.id());
    let node = |name| TreeNode::new(page.child(name), NodeKind::Group);
    let head = node("page-head");
    let suggestion = head.id.keyed("banner", "layout-suggestion");
    let mut root = TreeNode::new(page.clone(), NodeKind::Page).with_children([
        head.with_children([
            TreeNode::new(suggestion.clone(), NodeKind::Banner),
            TreeNode::new(page.child("page-head").child("title"), NodeKind::Info),
        ]),
        node("test"),
        node("split").with_child(TreeNode::new(
            page.child("split").child("tile"),
            NodeKind::Group,
        )),
        node("where"),
        node("custom"),
        node("keep"),
    ]);
    composition::place_panel_overlays(&mut root, |id| matches!(id.name(), Some("said" | "editor")));
    let names = |root: &TreeNode| {
        root.children
            .iter()
            .map(|node| node.id.name().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&root),
        [
            "page-head",
            "said",
            "test",
            "editor",
            "split",
            "where",
            "custom",
            "keep"
        ]
    );
    assert_eq!(root.children[0].children.len(), 1);
    assert_eq!(root.children[0].children[0].id, suggestion);
    let tree = Tree::of(root);
    let shown = composition::panel_list_nodes(&tree)
        .map(|node| &node.id)
        .collect::<Vec<_>>();
    assert!(!shown.contains(&&page.child("split").child("tile")));
    assert!(!shown.contains(&&page.child("where")));
    assert!(!shown.contains(&&page.child("custom")));
    assert!(shown.contains(&&page.child("keep")));

    let about = window().child("content").keyed("page", About.id());
    let group = |name| TreeNode::new(about.keyed("group", name), NodeKind::Group);
    let mut root = TreeNode::new(about.clone(), NodeKind::Page).with_children([
        group("session"),
        group("hidden"),
        group("log"),
    ]);
    composition::place_panel_overlays(&mut root, |id| id.name() == Some("said"));
    assert_eq!(root.children[0].id, about.child("said"));
    let tree = Tree::of(root);
    assert_eq!(
        composition::panel_list_nodes(&tree)
            .filter_map(|node| node.id.key("group"))
            .collect::<Vec<_>>(),
        ["log"]
    );
}

/// A panel that draws the page head itself keeps every band that waits for an answer there.
#[test]
fn a_panel_keeps_the_swap_offer_and_its_undo_from_the_page_head() {
    use tessera_ui::preferences::pages::notices::state::NoticesState;
    use tessera_ui::preferences::{SwapOfferRow, SwapUndoRow};

    let page = window().child("content").keyed("page", Layouts.id());
    let head = page.child("page-head");
    let mut notices = NoticesState::new(window(), window().child("content"), true, false);
    notices.offer_swap(
        &Some(SwapOfferRow {
            id: "offer".to_owned(),
            layout: "Wide".to_owned(),
            conflict: "Music needs more room.".to_owned(),
            outside_cycle: false,
        }),
        &Some(SwapUndoRow {
            id: "before".to_owned(),
            receipt: "Music and Messages swapped places.".to_owned(),
        }),
    );
    let bands = notices.swap_bands_under(&head);
    assert_eq!(bands.len(), 2);
    let title = TreeNode::new(head.child("title"), NodeKind::Info);
    let mut root = TreeNode::new(page, NodeKind::Page).with_child(
        TreeNode::new(head.clone(), NodeKind::Group)
            .with_child(title)
            .with_children(bands.clone()),
    );
    composition::place_panel_overlays(&mut root, |id| *id == head);
    assert_eq!(root.children[0].children, bands);
}

#[test]
fn settings_groups_keep_actions_at_the_first_button_and_only_fold_compatible_rows() {
    use tessera_ui::toolkit::component::settings::{first_settings_button, settings_group_is_line};
    let root = window().child("group");
    let part = |name, kind| TreeNode::new(root.child(name), kind);
    let compatible = part("items", NodeKind::Group).with_children([
        part("title", NodeKind::Info),
        part("a", NodeKind::Button),
        part("comment", NodeKind::Note),
        part("b", NodeKind::Button),
    ]);
    assert!(settings_group_is_line(&compatible, false));
    assert_eq!(
        first_settings_button(&compatible).map(|part| &part.id),
        Some(&root.child("a"))
    );
    let mixed = compatible.with_child(part("switch", NodeKind::Switch));
    assert!(!settings_group_is_line(&mixed, false));
    assert_eq!(
        first_settings_button(&mixed).map(|part| &part.id),
        Some(&root.child("a"))
    );
}

#[test]
fn a_settings_page_child_is_drawn_as_the_block_its_shape_declares() {
    use tessera_ui::toolkit::component::settings::{SettingsBlock, settings_block};
    use tessera_ui::toolkit::component::{GroupFrame, HeadingLevel};
    let root = window().child("page");
    let part = |name, kind| TreeNode::new(root.child(name), kind);
    let row = || part("row", NodeKind::ListRow);
    let framed = |mut node: TreeNode| {
        node.frame = GroupFrame::Framed;
        node
    };
    let group = |name| part(name, NodeKind::Group);
    let card = || part("card", NodeKind::Card);
    let heading = part("title", NodeKind::Info).with_heading(HeadingLevel::Two);
    let switch = || part("switch", NodeKind::Switch);
    for (what, node, block) in [
        (
            "a picture",
            part("p", NodeKind::Preview),
            SettingsBlock::Spacing,
        ),
        (
            "a framed group with no row",
            framed(group("g")).with_child(switch()),
            SettingsBlock::Integration,
        ),
        (
            "a group with no form row",
            group("g").with_child(switch()),
            SettingsBlock::Tree,
        ),
        (
            "a card with no form row",
            card().with_child(switch()),
            SettingsBlock::Tree,
        ),
        (
            "a framed group of rows",
            framed(group("g")).with_child(row()),
            SettingsBlock::Titled,
        ),
        (
            "an untitled group of a card",
            group("g").with_child(card().with_child(row())),
            SettingsBlock::Titled,
        ),
        (
            "a card of rows",
            card().with_child(row()),
            SettingsBlock::Card,
        ),
        (
            "a group with a heading of its own",
            group("g").with_children([heading, card().with_child(row())]),
            SettingsBlock::Flow,
        ),
        (
            "the actions of the page",
            group("actions").with_child(switch()),
            SettingsBlock::Single,
        ),
        (
            "a group of tools",
            group("g").with_child(group("tool")),
            SettingsBlock::Single,
        ),
        (
            "a button of the page",
            part("b", NodeKind::Button),
            SettingsBlock::Button,
        ),
        ("a loose row", row(), SettingsBlock::Single),
    ] {
        assert_eq!(settings_block(&node), block, "{what}");
    }
}

#[test]
fn a_form_label_closes_with_the_punctuation_of_its_language_unless_it_is_a_title() {
    let label = |locale, title| {
        composition::form_label(
            &tessera_i18n::Localizer::with_locale(locale),
            "Margin",
            title,
        )
    };
    assert_eq!(label("en", false), "Margin:");
    assert_eq!(label("fr", false), "Margin\u{a0}:");
    assert_eq!(label("ja", false), "Margin：");
    assert_eq!(label("fr", true), "Margin");
}

#[test]
fn every_section_has_one_panel_and_only_rules_and_layouts_name_a_title() {
    use tessera_ui::preferences::navigation::SectionPanel;
    for (section, role, title) in [
        (Application, "settings", None),
        (Session, "areas", None),
        (Layouts, "layouts", Some("ui-section-layouts-available")),
        (Rules, "rules", Some("ui-label-rules-list")),
        (Spacing, "settings", None),
        (Shortcuts, "shortcuts", None),
        (Mouse, "settings", None),
        (About, "about", None),
    ] {
        let panel = SectionPanel::of(section);
        assert_eq!(panel.role(), role, "{section:?}");
        assert_eq!(panel.title_id().map(|id| id.as_str()), title, "{section:?}");
        assert!(panel.inline(), "{section:?}");
        assert_eq!(SectionPanel::by_role(role), Some(panel));
    }
    assert_eq!(SectionPanel::by_role(""), None);
}

#[test]
fn settings_folder_selection_ignores_empty_and_rejected_paths() {
    use std::path::PathBuf;
    use tessera_ui::preferences::window_controller::FolderChoice;
    assert!(matches!(
        FolderChoice::from_local_selection(true, None),
        FolderChoice::Cancelled
    ));
    assert!(matches!(
        FolderChoice::from_local_selection(true, Some(PathBuf::new())),
        FolderChoice::Cancelled
    ));
    assert!(matches!(
        FolderChoice::from_local_selection(false, Some(PathBuf::from("/layouts"))),
        FolderChoice::Cancelled
    ));
    assert!(
        matches!(FolderChoice::from_local_selection(true, Some(PathBuf::from("/layouts"))), FolderChoice::Selected(path) if path == std::path::Path::new("/layouts"))
    );
}
