// SPDX-License-Identifier: GPL-3.0-or-later
//! Every text the core declares on a page is drawn by the window: a row, a button or a note the
//! QML does not reach at the place the tree holds it is a fault, whatever the page.

use super::areas_common;
use crate::support;
use crate::support::fixtures::OpenWindow;
use std::collections::BTreeSet;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};

/// `text` as it is compared: without isolation marks and the colon of a form label.
fn compared(text: &str) -> String {
    areas_common::plain(text)
        .trim_end_matches([':', ' '])
        .replace(['\n', '\t'], " ")
}

/// The nodes under `node` the reader sees now: a closed fold hides its body.
fn shown<'a>(node: &'a TreeNode, out: &mut Vec<&'a TreeNode>) {
    out.push(node);
    if node.kind == NodeKind::Fold && node.state != NodeState::Checked(true) {
        return;
    }
    for child in &node.children {
        shown(child, out);
    }
}

/// The ends of the ids whose text no item paints as it stands: the name a reader hears for a
/// picture or a control beside its own label, a sentence drawn joined to the one before it, and the
/// note drawn as rich text. The name of an area card (`card:<area>`) is spoken too.
const NOT_PAINTED: [&str; 10] = [
    "/diagram",
    "/spacing-preview",
    "/thumbnail",
    "/controls/recorder",
    "/small-windows/threshold",
    "/says/select",
    "/board",
    "/layout",
    "/areas/hint/more",
    "/group:hidden/hint",
];

/// The nodes of the page shown whose text no visible item draws, as `id: text`.
pub(super) fn undrawn(open: &OpenWindow) -> Vec<String> {
    let app = open.app();
    let controller = app.controller();
    let page = controller.page().expect("a page is shown");
    let mut nodes = Vec::new();
    shown(page.tree().root(), &mut nodes);
    let dump = open.root.tree_dump().expect("the window's tree");
    let drawn: BTreeSet<String> = dump
        .lines()
        .filter_map(|line| line.split('\t').nth(7))
        .map(compared)
        .collect();
    let factory = app.factory();
    nodes
        .into_iter()
        .filter_map(|node| {
            let id = node.id.to_string();
            let area_card = id
                .rsplit('/')
                .next()
                .is_some_and(|last| last.starts_with("card:"));
            if area_card || NOT_PAINTED.iter().any(|end| id.ends_with(end)) {
                return None;
            }
            let text = compared(factory.record(&node.id)?.text.as_deref()?);
            (!text.is_empty() && !drawn.contains(&text)).then(|| format!("{id}: {text}"))
        })
        .collect()
}

/// Checks the page shown at the wide and the compact width; the faults of both.
pub(super) fn undrawn_at_both_widths(open: &OpenWindow) -> Vec<String> {
    let mut faults = Vec::new();
    for width in ["1120", "430"] {
        assert!(open.root.set_text("preferences", "fixedWidth", width));
        support::settle();
        // Delegates come late on a busy host: only what stays missing is a fault.
        support::until(|| undrawn(open).is_empty());
        faults.extend(
            undrawn(open)
                .into_iter()
                .map(|fault| format!("{width} px: {fault}")),
        );
    }
    faults
}

crate::support::qt_tests! {
    fn every_text_the_core_declares_is_drawn_on_every_page() {
        let open = OpenWindow::builder()
            .model(areas_common::model())
            .edit(|model| model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS].into_iter().collect())
            .windows(areas_common::windows())
            .open();
        check_pages(&open, &[]);
    }
}

pub(super) fn check_pages(open: &OpenWindow, expected: &[tessera_ui::SectionId]) {
    let pages = open.state.pages();
    assert!(!pages.is_empty());
    for section in expected {
        assert!(
            pages.iter().any(|page| page.section == *section),
            "{section:?}"
        );
    }
    assert!(open.root.set_text("preferences", "compactWidth", "680"));
    // Tall enough for a list to build every delegate.
    assert!(open.root.set_text("preferences", "openHeight", "6000"));
    let mut faults = Vec::new();
    for page in pages {
        open.show(page.section);
        assert!(
            open.app()
                .controller()
                .page()
                .unwrap()
                .tree()
                .nodes()
                .any(|node| node.text.is_some())
        );
        faults.extend(undrawn_at_both_widths(open));
    }
    assert!(faults.is_empty(), "not drawn:\n{}", faults.join("\n"));
}
