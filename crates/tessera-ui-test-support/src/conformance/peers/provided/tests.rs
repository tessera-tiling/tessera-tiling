// SPDX-License-Identifier: GPL-3.0-or-later

use tessera_i18n::Localizer;

use super::{
    ProvidedNode, assert_provider_values_match, contributed_page_tree, control_and_rule_form_tree,
    layout_suggestion_page_tree,
};
use crate::preferences::edit::{ControlId, row_body};
use crate::preferences::pages::dialogs;
use crate::toolkit::component::{NodeKind, Tree, TreeNode};
use crate::toolkit::profile::Profile;

struct UnitProfile;
impl Profile for UnitProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = ();
    fn role(_kind: NodeKind) -> Self::Role {}
    fn sidebar_role() -> Self::Role {}
}

#[test]
fn the_tree_holds_the_band_and_the_rows_and_no_control() {
    let tree = layout_suggestion_page_tree::<UnitProfile>();

    let banners = tree
        .nodes()
        .filter(|node| node.kind == NodeKind::Banner)
        .count();
    let rows = tree
        .nodes()
        .filter(|node| node.id.key("output").is_some() && node.kind == NodeKind::Group)
        .count();
    let controls = tree
        .nodes()
        .filter_map(|node| node.id.to_string().rsplit('/').next().map(str::to_owned))
        .filter(|last| {
            last.split_once(':')
                .is_some_and(|(_, key)| ControlId::parse(key).is_some())
        })
        .count();

    assert_eq!((banners, rows, controls), (1, 2, 0));
}

/// What a provider that carries every core value over keeps of `trees`.
fn faithful(trees: &[Tree], localizer: &Localizer) -> Vec<ProvidedNode> {
    trees
        .iter()
        .flat_map(Tree::nodes)
        .map(|node| {
            let id = node.id.to_string();
            let key = id
                .rsplit('/')
                .next()
                .and_then(|last| last.split_once(':'))
                .map(|(_, key)| key.to_owned());
            let text = match key.as_deref().and_then(ControlId::parse) {
                Some(control) => control.label_id().text(localizer),
                None => node
                    .text
                    .as_ref()
                    .map(|text| text.resolve(localizer))
                    .unwrap_or_default(),
            };
            ProvidedNode {
                kind: format!("{:?}", node.kind),
                default_button: dialogs::default_button(node).map(|button| button.to_string()),
                row_body: row_body(key.as_deref().unwrap_or_default())
                    .as_str()
                    .to_owned(),
                key,
                text,
                selected: node.selected,
                id,
            }
        })
        .collect()
}

#[test]
fn the_contributed_page_is_checked_against_its_own_nodes() {
    let localizer = Localizer::with_locale("en");
    let trees = [control_and_rule_form_tree(), contributed_page_tree()];

    assert_provider_values_match(&trees, &localizer, &faithful(&trees, &localizer), &|_| {
        false
    });
}

#[test]
fn a_provider_that_rewords_the_refusal_of_a_contributed_page_fails_the_core_values_check() {
    let localizer = Localizer::with_locale("en");
    let trees = [contributed_page_tree()];
    let mut provided = faithful(&trees, &localizer);
    let refusal = provided
        .iter_mut()
        .find(|node| node.text == "refused")
        .expect("the refusal is provided");
    refusal.text = "rejected".to_owned();

    let failed = tessera_backend_test_support::expected_panic::expect_refusal("text of", || {
        assert_provider_values_match(&trees, &localizer, &provided, &|_| false);
    });
    assert!(failed.contains("text of"));
}

#[test]
fn a_provider_that_rewords_any_suggestion_text_fails_the_core_values_check() {
    let localizer = Localizer::with_locale("en");
    let suggestion = layout_suggestion_page_tree::<UnitProfile>();
    let trees = [control_and_rule_form_tree(), suggestion.clone()];
    let provided = faithful(&trees, &localizer);
    assert_provider_values_match(&trees, &localizer, &provided, &|_| false);

    let worded: Vec<String> = suggestion
        .nodes()
        .filter(|node| node.text.is_some())
        .map(|node| node.id.to_string())
        .collect();
    let accepted: Vec<&String> = worded
        .iter()
        .filter(|id| {
            let mut reworded = provided.clone();
            for node in reworded.iter_mut().filter(|node| &node.id == *id) {
                node.text.push_str(" (provider)");
            }
            {
                tessera_backend_test_support::expected_panic::expect_refusal(
                    &format!("of {id}"),
                    || {
                        assert_provider_values_match(&trees, &localizer, &reworded, &|_| false);
                    },
                );
                false
            }
        })
        .collect();

    assert!(!worded.is_empty(), "the suggestion tree shows words");
    assert_eq!(accepted, Vec::<&String>::new());
}

#[test]
#[should_panic(expected = "no native peer")]
fn a_missing_contributed_node_fails_the_core_values_check() {
    let localizer = Localizer::with_locale("en");
    let trees = [control_and_rule_form_tree(), contributed_page_tree()];
    let mut provided = faithful(&trees, &localizer);
    let refusal = provided
        .iter()
        .position(|node| node.text == "refused")
        .unwrap();
    provided.remove(refusal);
    assert_provider_values_match(&trees, &localizer, &provided, &|_| false);
}

/// A provider that leaves out one text or button of a failure fails, whichever it is.
#[test]
fn a_provider_that_leaves_out_a_part_of_a_failure_fails_the_core_values_check() {
    let localizer = Localizer::with_locale("en");
    let [issues, sheet, band] = super::failure_parts();
    let trees = [control_and_rule_form_tree(), issues, sheet, band];
    let provided = faithful(&trees, &localizer);
    assert_provider_values_match(&trees, &localizer, &provided, &|_| false);
    let parts = super::drawn_in_full();
    assert!(parts.len() > 15, "{parts:?}");
    for part in parts {
        let mut incomplete = provided.clone();
        incomplete.retain(|node| node.id != part);
        let failed =
            tessera_backend_test_support::expected_panic::expect_refusal("no native peer", || {
                assert_provider_values_match(&trees, &localizer, &incomplete, &|_| false);
            });
        assert!(failed.contains("no native peer"), "{part} may be missing");
    }
}

#[test]
fn the_body_of_a_closed_fold_needs_no_peer() {
    let localizer = Localizer::with_locale("en");
    let mut trees = crate::toolkit::reference::reference_trees();
    trees.push(control_and_rule_form_tree());
    let mut provided = faithful(&trees, &localizer);
    let body = provided
        .iter()
        .position(|node| node.id.ends_with("/custom/note:hint"))
        .expect("the reference trees have a closed fold with a note");
    provided.remove(body);
    assert_provider_values_match(&trees, &localizer, &provided, &|_| false);
}

#[test]
fn only_a_named_node_may_have_no_peer() {
    let localizer = Localizer::with_locale("en");
    let mut trees = crate::toolkit::reference::reference_trees();
    trees.push(control_and_rule_form_tree());
    let mut provided = faithful(&trees, &localizer);
    provided.retain(|node| node.kind != "TrayMenu");
    let check = |without_peer: &dyn Fn(&TreeNode) -> bool| {
        assert_provider_values_match(&trees, &localizer, &provided, without_peer);
    };
    check(&|node| node.kind == NodeKind::TrayMenu);
    tessera_backend_test_support::expected_panic::expect_refusal("no native peer", || {
        check(&|_| false)
    });
}
