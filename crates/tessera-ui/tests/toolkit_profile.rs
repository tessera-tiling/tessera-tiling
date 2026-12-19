// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{LayoutSpec, Rect, SizeRule, value_box_width};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::{Profile, RoleSite};

struct TestProfile;

impl Profile for TestProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;

    fn role(kind: NodeKind) -> Self::Role {
        kind
    }

    fn sidebar_role() -> Self::Role {
        NodeKind::Sidebar
    }
}

#[test]
fn single_choice_threshold_uses_the_core_measure() {
    assert_eq!(Measure::FEW_OPTIONS, 5);
    assert_eq!(TestProfile::FEW_OPTIONS, Measure::FEW_OPTIONS);
    assert_eq!(
        TestProfile::single_choice_role(Measure::FEW_OPTIONS),
        NodeKind::Radio
    );
    assert_eq!(
        TestProfile::single_choice_role(Measure::FEW_OPTIONS + 1),
        NodeKind::Choice
    );
}

#[test]
fn empty_title_is_untitled_in_tree_and_resolved_profile_sites() {
    let tree_node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("group"),
        NodeKind::Group,
    )
    .with_text(TextRef::verbatim(""));
    let resolved = ResolvedNode::of(
        &tree_node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );

    let tree_site = RoleSite::of_tree(&tree_node, None);
    let resolved_site = RoleSite::of_resolved(&resolved, None);
    assert!(!tree_site.titled);
    assert_eq!(tree_site.titled, resolved_site.titled);
}

/// Only a number the core sizes as a number box is the plain value box of its row: a number of
/// another size, and any other kind at that size, is not.
#[test]
fn only_a_number_box_wide_number_is_the_value_box_of_its_row() {
    let boxed = LayoutSpec {
        size: SizeRule::Metric(Measure::NumberBoxWidth),
        ..LayoutSpec::of(NodeKind::Number)
    };
    assert_eq!(
        value_box_width(NodeKind::Number, &boxed),
        Some(Measure::NumberBoxWidth)
    );
    assert_eq!(
        value_box_width(NodeKind::Number, &LayoutSpec::of(NodeKind::Number)),
        None
    );
    let filled = LayoutSpec {
        size: SizeRule::Fill,
        ..LayoutSpec::of(NodeKind::Number)
    };
    assert_eq!(value_box_width(NodeKind::Number, &filled), None);
    assert_eq!(value_box_width(NodeKind::Entry, &boxed), None);
}
