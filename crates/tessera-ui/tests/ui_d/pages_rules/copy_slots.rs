// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use rstest::rstest;
use tessera_ui_test_support::assert_eq;

#[rstest]
#[case("en")]
#[case("pt-BR")]
#[case("es")]
#[case("fr")]
#[case("de")]
#[case("it")]
#[case("ru")]
#[case("zh-CN")]
#[case("ja")]
#[case("ko")]
fn workspace_chain_keeps_the_full_outcome_and_its_destination(#[case] locale: &str) {
    let localizer = Rc::new(Localizer::with_locale(locale));
    let model = Setup::default().model(&localizer);
    let state = RulesState::new(
        model.clone(),
        Rc::clone(&localizer),
        Rc::new(|| OpenWindows::Listed(vec![firefox()])),
        None,
    );
    let page = rules::page(&content(), &state, &model, None, None);
    let tree = Tree::new(
        TreeNode::new(window(), NodeKind::Window)
            .with_child(TreeNode::new(content(), NodeKind::Page).with_child(page)),
    )
    .unwrap();
    let lines = rules::page_id(&content())
        .child("test")
        .child("verdict")
        .child("lines");
    let main = node_of(&tree, &lines.keyed("line", "1").child("what"));
    let chain = node_of(&tree, &lines.child("chain").child("trail"));
    let main = main.text.as_ref().unwrap();
    let chain = chain.text.as_ref().unwrap();
    let (_, TextArg::Text(outcome)) = chain
        .args
        .iter()
        .find(|(name, _)| *name == "outcome")
        .unwrap()
    else {
        panic!("the chain outcome is localized text")
    };
    assert_eq!(outcome.id, "ui-rules-verdict-area-open");
    assert_eq!(outcome.args, main.args);
    assert_eq!(outcome.resolve(&localizer), main.resolve(&localizer));
    if locale == "en" {
        assert_eq!(main.resolve(&localizer), "Opens in Workspace 1");
        assert_eq!(
            chain.resolve(&localizer),
            "Firefox → Firefox · all windows → Opens in Workspace 1"
        );
    }
}
