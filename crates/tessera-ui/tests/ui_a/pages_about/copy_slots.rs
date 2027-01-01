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
fn session_count_uses_the_sentence_beside_its_label(
    #[case] locale: &str,
    #[values(430, 1120)] width: u32,
) {
    let mut model = reported();
    let summary = model.debug.diagnostic_summary.as_mut().unwrap();
    summary.managed_window_count = 9;
    summary.window_count = 999;
    let localizer = Rc::new(Localizer::with_locale(locale));
    let state = AboutState::new(model.clone(), Rc::clone(&localizer));
    let page = page(&content(), &state, &model);
    let row = page
        .nodes()
        .find(|n| n.id.key("row") == Some("windows"))
        .unwrap();
    let value = &row.children[0];
    let name = value.text.as_ref().unwrap();
    let visible = match &value.state {
        NodeState::Text(data) => data.clone(),
        _ => name.resolve(&localizer),
    };
    assert_eq!(name.id, "ui-debug-session-windows");
    assert_eq!(name.args, vec![("count", TextArg::Count(9))]);
    assert_eq!(visible, name.resolve(&localizer));
    assert!(value.selectable);
    assert_eq!(value.id, row.id.child("value"));
    assert_eq!(
        row.layout.compact,
        tessera_ui::toolkit::layout::Compact::Keep
    );
    if locale == "en" {
        assert_eq!(
            row.text.as_ref().unwrap().resolve(&localizer),
            "Arranged windows"
        );
        assert_eq!(visible, "Windows in this session: 9");
    }
    let (row_id, value_id) = (row.id.clone(), value.id.clone());
    let frames = frames_in_window(&tree_of(page), width);
    let (row, value) = (rect_of(&frames, &row_id), rect_of(&frames, &value_id));
    assert!(value.x >= row.x && value.y >= row.y);
    assert!(f64::from(value.x) + f64::from(value.width) <= f64::from(row.x) + f64::from(row.width));
    assert!(
        f64::from(value.y) + f64::from(value.height) <= f64::from(row.y) + f64::from(row.height)
    );
}
