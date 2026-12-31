// SPDX-License-Identifier: GPL-3.0-or-later
//! Selects and partitions page content before its native peers are mounted.
use crate::SectionId;
use crate::toolkit::{
    component::{NodeKind, Tree, TreeNode},
    id::NodeId,
};
use tessera_i18n::Localizer;

/// The text of a form row's label: beside its control it closes with the punctuation of the
/// language; as the `title` of a card row or of stacked options it stands alone.
pub fn form_label(localizer: &Localizer, label: &str, title: bool) -> String {
    if title {
        return label.to_owned();
    }
    localizer.text_with_pairs(
        tessera_i18n::ids::UI_FORM_LABEL,
        &[("label", label.to_owned())],
    )
}

pub fn opening_page(
    visible: bool,
    requested: Option<&str>,
    remembered: impl FnOnce() -> Option<SectionId>,
    active: impl FnOnce() -> SectionId,
) -> Option<&str> {
    requested.or_else(|| (!visible).then(|| remembered().unwrap_or_else(active).id()))
}

pub const fn page_miniatures(section: SectionId) -> bool {
    matches!(
        section,
        SectionId::Application | SectionId::Spacing | SectionId::Mouse | SectionId::Session
    )
}

pub const fn separate_floating_tree(section: SectionId) -> bool {
    matches!(section, SectionId::Session)
}

pub const fn floating_scroller(section: SectionId) -> bool {
    matches!(
        section,
        SectionId::Session | SectionId::Rules | SectionId::Shortcuts
    )
}

pub fn with_page_dialog(
    section: SectionId,
    page: Tree,
    dialog: Option<&TreeNode>,
    window: &NodeId,
    content: &NodeId,
) -> Tree {
    let wrapped = !matches!(
        section,
        SectionId::Session | SectionId::About | SectionId::Shortcuts
    );
    let page_dialog = dialog.filter(|node| node.id.is_child_of(&page.root().id));
    if !wrapped && dialog.is_none() {
        return page;
    }
    let mut body = page.root().clone();
    if let Some(node) = page_dialog {
        body.children.push(node.clone());
        if !wrapped {
            return Tree::of(body);
        }
    }
    let content = TreeNode::new(content.clone(), NodeKind::Group).with_child(body);
    let mut root = TreeNode::new(window.clone(), NodeKind::Group).with_child(content);
    if let Some(node) = dialog.filter(|node| node.id.is_child_of(window)) {
        root.children.push(node.clone());
    }
    Tree::of(root)
}

pub fn split_page_float(tree: &Tree) -> (Tree, Tree) {
    let mut body = tree.root().clone();
    let page = body.id.clone();
    let floating = [page.child("selection"), page.keyed("toast", "moved")];
    let (over, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut body.children)
        .into_iter()
        .partition(|child| floating.contains(&child.id));
    body.children = kept;
    (
        Tree::of(body),
        Tree::of(TreeNode::new(page, NodeKind::Group).with_children(over)),
    )
}

pub const fn page_cards(has_diagram: bool, in_card: bool) -> bool {
    has_diagram || in_card
}

pub fn panel_keeps_row_model(role: &str) -> bool {
    !matches!(role, "about" | "layouts")
}

pub const fn panel_offers_open(has_panel: bool, inline: bool, titled: bool) -> bool {
    !has_panel && !inline && titled
}

pub const fn panel_back_role() -> &'static str {
    ""
}

pub const fn panel_shows_restart(rich_panel_open: bool, pending: bool) -> bool {
    !rich_panel_open && pending
}

pub fn failure_actions<T>(actions: &[T]) -> &[T] {
    &actions[..actions.len().min(2)]
}

pub fn failure_action_visible(index: usize, label: &str) -> bool {
    index != 0 || !label.is_empty()
}

pub const fn failure_band_visible(panel_open: bool, present: bool) -> bool {
    panel_shows_restart(panel_open, present)
}

pub fn page_header_separator(panel_open: bool, position: f64, origin: f64) -> bool {
    !panel_open && position > origin + 1.0
}

pub const fn retry_missing_footer(missing: bool, passes: i32) -> bool {
    missing && passes < 5
}

/// Whether the line `index` of a banner is drawn muted: a detail under the title, except on the
/// tint of a failure or a warning (`alarm`), where the muted ink has too little contrast.
pub const fn banner_line_muted(alarm: bool, index: i32) -> bool {
    !alarm && index != 0
}

pub fn place_panel_overlays(root: &mut TreeNode, whole: impl Fn(&NodeId) -> bool) {
    // The shell draws the page head, except the bands of the panel that wait for an answer.
    let asks = |band: &TreeNode| {
        matches!(band.id.name(), Some("swap-offer" | "swap-undo"))
            || band.id.key("banner") == Some("layout-suggestion")
    };
    for head in &mut root.children {
        if head.id.name() != Some("page-head") {
            continue;
        }
        if whole(&head.id) || head.children.iter().any(asks) {
            let bands = std::mem::take(&mut head.children).into_iter().filter(asks);
            *head = TreeNode::new(head.id.clone(), NodeKind::Group).with_children(bands);
        }
    }
    for (name, above) in [("said", "page-head"), ("editor", "test")] {
        let id = root.id.child(name);
        if whole(&id) {
            let at = root
                .children
                .iter()
                .position(|part| part.id.name() == Some(above))
                .map_or(0, |at| at + 1);
            root.children.insert(at, TreeNode::new(id, NodeKind::Group));
        }
    }
}

pub fn panel_list_nodes(tree: &Tree) -> impl Iterator<Item = &TreeNode> {
    let page = tree.root().id.key("page");
    let layouts = page == Some(SectionId::Layouts.id());
    let about = page == Some(SectionId::About.id());
    let apart: Vec<_> = if layouts {
        tree.nodes()
            .filter(|node| matches!(node.id.name(), Some("split" | "where" | "custom")))
            .map(|node| &node.id)
            .collect()
    } else {
        Vec::new()
    };
    tree.nodes().filter(move |node| {
        !apart
            .iter()
            .any(|root| node.id == **root || node.id.is_under(root))
            && !(about && matches!(node.id.key("group"), Some("session" | "hidden")))
    })
}

#[cfg(test)]
mod feedback_tests {
    #[test]
    fn only_the_details_of_an_offer_are_muted() {
        assert!(!super::banner_line_muted(false, 0));
        assert!(super::banner_line_muted(false, 1));
        assert!(!super::banner_line_muted(true, 0));
        assert!(!super::banner_line_muted(true, 1));
    }
    #[test]
    fn header_separator_waits_until_the_list_has_scrolled_past_one_pixel() {
        assert!(!super::page_header_separator(false, 11.0, 10.0));
        assert!(super::page_header_separator(false, 11.1, 10.0));
        assert!(!super::page_header_separator(true, 20.0, 10.0));
    }
    #[test]
    fn missing_footer_buttons_are_retried_at_most_five_times() {
        assert!(super::retry_missing_footer(true, 4));
        assert!(!super::retry_missing_footer(true, 5));
        assert!(!super::retry_missing_footer(false, 0));
    }
    #[test]
    fn failure_band_is_hidden_under_a_rich_panel() {
        assert!(!super::failure_band_visible(true, true));
        assert!(super::failure_band_visible(false, true));
        assert!(!super::failure_band_visible(false, false));
    }
    #[test]
    fn empty_primary_action_is_hidden_but_a_second_action_is_visible() {
        assert!(!super::failure_action_visible(0, ""));
        assert!(super::failure_action_visible(0, "Retry"));
        assert!(super::failure_action_visible(1, ""));
    }
    #[test]
    fn failure_band_offers_at_most_two_actions_in_order() {
        assert_eq!(super::failure_actions(&[1, 2, 3]), &[1, 2]);
        assert_eq!(super::failure_actions(&[1]), &[1]);
        assert!(super::failure_actions::<u8>(&[]).is_empty());
    }
}
