// SPDX-License-Identifier: GPL-3.0-or-later
//! What a node declares so no library decides it: the name of the "adjust each side"
//! switch, the size of a switch, the card that holds a group of rows and the unit of a number
//! in its accessible name.

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::{mouse, spacing};
use tessera_ui::toolkit::component::{NodeKind, PreviewSpacing, TextArg, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::SizeRule;
use tessera_ui::toolkit::names::ControlSize;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, PreferencesPage, UiModel};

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

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn page_of(section: SectionId) -> PreferencesPage {
    let localizer = Localizer::with_locale("en");
    PreferencesDraft::from_model(UiModel::for_locale("en"))
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == section)
        .expect("the section is offered")
}

fn descendants(node: &TreeNode) -> Vec<&TreeNode> {
    let mut all = vec![node];
    for child in &node.children {
        all.extend(descendants(child));
    }
    all
}

/// The nodes of `node` that are not inside a card: the groups the page declares, not the
/// groups a card sets its rows apart in.
fn outside_cards(node: &TreeNode) -> Vec<&TreeNode> {
    let mut all = vec![node];
    for child in node
        .children
        .iter()
        .filter(|child| child.kind != NodeKind::Card)
    {
        all.extend(outside_cards(child));
    }
    all
}

fn appearance_page(sides: bool) -> TreeNode {
    spacing::page::<Plain>(
        &content(),
        &page_of(SectionId::Spacing),
        sides,
        PreviewSpacing::default(),
        &DrawnValues::DEFAULT,
    )
    .expect("the page builds")
}

fn mouse_page() -> TreeNode {
    mouse::page::<Plain>(
        &content(),
        &page_of(SectionId::Mouse),
        &tessera_ui::preferences::PreferencesModel::new(&Localizer::with_locale("en")),
    )
    .expect("the page builds")
}

fn node_of<'a>(page: &'a TreeNode, id: &NodeId) -> &'a TreeNode {
    descendants(page)
        .into_iter()
        .find(|node| &node.id == id)
        .unwrap_or_else(|| panic!("{:?} is not on the page", id))
}

#[test]
fn the_sides_switch_carries_the_text_of_its_row_in_both_forms() {
    for sides in [false, true] {
        let page = appearance_page(sides);
        let switch = node_of(&page, &spacing::sides_id(&content()));
        assert_eq!(switch.kind, NodeKind::Switch);
        assert_eq!(
            switch.text,
            Some(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_SIDES)),
            "sides {sides}: a screen reader reads the label, not the tooltip"
        );
    }
}

#[test]
fn every_switch_of_the_appearance_page_has_a_text_of_its_own() {
    for sides in [false, true] {
        let page = appearance_page(sides);
        for node in descendants(&page)
            .into_iter()
            .filter(|node| node.kind == NodeKind::Switch)
        {
            assert!(
                node.text.is_some() || node.accessible_name.is_some(),
                "sides {sides}: {:?} has no name",
                node.id
            );
        }
    }
}

#[test]
fn a_row_switch_declares_the_compact_scale_and_keeps_its_intrinsic_size() {
    for page in [appearance_page(false), appearance_page(true), mouse_page()] {
        let switches: Vec<&TreeNode> = descendants(&page)
            .into_iter()
            .filter(|node| node.kind == NodeKind::Switch)
            .collect();
        assert!(!switches.is_empty());
        for node in switches {
            assert_eq!(node.control_size, ControlSize::Compact, "{:?}", node.id);
            assert_eq!(node.layout.size, SizeRule::Intrinsic, "{:?}", node.id);
        }
    }
}

#[test]
fn a_group_of_rows_carries_the_card_that_holds_them() {
    for page in [appearance_page(false), appearance_page(true), mouse_page()] {
        for group in outside_cards(&page).into_iter().filter(|node| {
            node.kind == NodeKind::Group
                && node.id.is_child_of(&page.id)
                && node.id.key("group").is_some()
        }) {
            let outside = group
                .children
                .iter()
                .filter(|child| child.kind == NodeKind::ListRow)
                .count();
            assert_eq!(outside, 0, "{:?}: the rows sit in the card", group.id);
            let rows = descendants(group)
                .into_iter()
                .filter(|node| node.kind == NodeKind::ListRow)
                .count();
            assert!(rows > 0, "{:?} has no rows", group.id);
            let cards: Vec<&TreeNode> = group
                .children
                .iter()
                .filter(|child| child.kind == NodeKind::Card)
                .collect();
            assert_eq!(cards.len(), 1, "{:?}: the rows need one card", group.id);
            // Rows set apart in a group of their own (the four sides) still sit in the card.
            let held = descendants(cards[0])
                .into_iter()
                .filter(|node| node.kind == NodeKind::ListRow)
                .count();
            assert_eq!(held, rows, "{:?}: the card holds the rows", group.id);
        }
    }
}

#[test]
fn a_number_with_a_unit_names_its_unit_to_a_screen_reader() {
    let page = appearance_page(true);
    let group = spacing::page_id(&content()).keyed("group", "ui-section-spacing-screen-edges");
    let row = group
        .child("card")
        .keyed("row", "padding-each-side")
        .keyed("group", "padding-sides")
        .keyed("group", "top-right")
        .keyed("row", ControlId::PaddingTop.id());
    let number = node_of(&page, &row.child("control"));
    assert_eq!(number.kind, NodeKind::Number);
    let name = number
        .accessible_name
        .as_ref()
        .expect("the number names its unit");
    assert_eq!(
        name,
        &TextRef::new(tessera_i18n::ids::UI_CAPTION_WITH_UNIT)
            .arg(
                "label",
                TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_TOP))
            )
            .arg(
                "unit",
                TextArg::Text(TextRef::new(tessera_i18n::ids::UI_UNIT_PIXELS))
            )
    );
    let spoken = name.resolve(&Localizer::with_locale("en"));
    assert!(spoken.contains("px"), "{spoken}");
}

#[test]
fn a_number_without_a_unit_names_nothing_else() {
    let page = mouse_page();
    for node in descendants(&page)
        .into_iter()
        .filter(|node| node.kind == NodeKind::Number)
    {
        assert!(
            node.accessible_name.is_none(),
            "{:?} has no unit to name",
            node.id
        );
    }
}
