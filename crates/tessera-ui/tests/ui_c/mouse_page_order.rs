// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page leads with the native-tiling warning and opens the Movement card with the
//! drag-modifier row (`.banner.warn` first, `.row.mouse-drag-head` inside the card).

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::mouse;
use tessera_ui::preferences::{BackendFacts, NATIVE_DRAG_TILING};
use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, Compact, Inset, Weight, container_hints};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn page(native_tiling: bool) -> TreeNode {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let localizer = Localizer::with_locale("en");
    let mut model = UiModel::for_locale("en");
    model.preferences.debug.backend = native_tiling.then(|| BackendFacts {
        id: "macos".to_owned(),
        experimental: false,
        capabilities: vec![(NATIVE_DRAG_TILING.to_owned(), "native")],
    });
    let page = PreferencesDraft::from_model(model.clone())
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == SectionId::Mouse)
        .expect("the Mouse section is offered");
    mouse::page::<Plain>(&content, &page, &model.preferences).expect("the page builds")
}

#[test]
fn the_native_tiling_warning_is_the_first_node_of_the_page() {
    let root = page(true);
    assert_eq!(root.children[0].kind, NodeKind::Banner);
    assert!(
        page(false)
            .children
            .iter()
            .all(|n| n.kind != NodeKind::Banner)
    );
}

#[test]
fn only_the_title_of_the_native_tiling_warning_is_bold() {
    let root = page(true);
    let banner = &root.children[0];
    assert_ne!(banner.layout.weight, Weight::Bold, "the banner is not bold");
    let lines = &banner.children[0].children;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].look, Look::BannerTitle);
    assert_eq!(lines[0].layout.weight, Weight::Semibold);
    assert_eq!(
        lines[0].text,
        Some(TextRef::new(
            tessera_i18n::ids::UI_MOUSE_NATIVE_TILING_TITLE
        ))
    );
    assert_eq!(lines[1].look, Look::BannerDetail);
    assert_ne!(lines[1].layout.weight, Weight::Bold);
    assert_eq!(
        lines[1].text,
        Some(TextRef::new(
            tessera_i18n::ids::UI_MOUSE_NATIVE_TILING_WARNING
        ))
    );
}

#[test]
fn the_drag_modifier_row_is_the_first_row_of_the_movement_card() {
    let root = page(false);
    let movement = root
        .children
        .iter()
        .find(|node| node.id.to_string().contains("ui-section-mouse-movement"))
        .expect("the Movement group");
    let card = movement
        .children
        .iter()
        .find(|node| node.kind == NodeKind::Card)
        .expect("the Movement card");
    assert!(
        card.children[0].id.to_string().ends_with("drag-modifier"),
        "{:?}",
        card.children[0].id
    );
    let header = &card.children[0];
    let row = card
        .children
        .iter()
        .skip(1)
        .find(|node| node.kind == NodeKind::ListRow)
        .expect("a control row");
    assert_eq!(header.kind, NodeKind::ListRow);
    assert_eq!(header.layout.axis, Axis::Horizontal);
    assert_eq!(header.layout.compact, Compact::Keep);
    assert!(header.children[0].layout.wrap);
    assert_eq!(header.children[1].kind, NodeKind::Link);
    assert_eq!(header.layout.size, row.layout.size);
    // `.row { gap: 16px }` parts the keycaps from the link, as in any other row.
    assert_eq!(header.layout.gap, row.layout.gap);
    let card_metrics = DrawnValues::DEFAULT.card;
    let expected = Some(Inset::Drawn {
        inline: card_metrics.padding_inline,
        block: card_metrics.padding_block,
        top: 0,
    });
    assert_eq!(
        container_hints(header, false, &DrawnValues::DEFAULT).pad,
        expected
    );
    assert_eq!(
        container_hints(row, false, &DrawnValues::DEFAULT).pad,
        expected
    );
}

fn links_to_shortcuts<'a>(node: &'a TreeNode, out: &mut Vec<(&'a TreeNode, &'a TreeNode)>) {
    for child in &node.children {
        if child.kind == NodeKind::Link && child.opens == Some(SectionId::Shortcuts) {
            out.push((node, child));
        }
        links_to_shortcuts(child, out);
    }
}

#[test]
fn the_mouse_page_links_to_shortcuts_from_the_drag_modifier_row_and_has_no_commands_card() {
    let root = page(false);
    let mut links = Vec::new();
    links_to_shortcuts(&root, &mut links);
    assert_eq!(links.len(), 1, "one way into Shortcuts");
    let (parent, link) = links[0];
    assert!(
        parent.id.to_string().ends_with("drag-modifier"),
        "the link is on the drag-modifier row, not in a card of its own: {:?}",
        parent.id
    );
    assert_eq!(
        link.text,
        Some(TextRef::new(tessera_i18n::ids::UI_MOUSE_SHORTCUTS_LINK))
    );
    let cards_with_link = root
        .children
        .iter()
        .filter(|group| {
            group.children.iter().any(|card| {
                card.kind == NodeKind::Card && card.children.iter().any(|row| row.id == parent.id)
            })
        })
        .count();
    assert_eq!(cards_with_link, 1, "the row sits in the Movement card");
}
