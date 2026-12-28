// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::{component::NumberState, input::numeric::*};

#[test]
fn number_boxes_and_slider_tracks_keep_different_bounds() {
    let n = NumberState {
        value: 90,
        low: 10,
        high: 80,
        step: 1,
        draft: None,
    };
    assert_eq!(n.knob_value(), 80);
    assert_eq!(NumberState::BOX_HIGH, 4_294_967_295);
    assert!(!refused_draft("4294967295"));
    assert!(refused_draft("4294967296"));
    assert!(!refused_draft(""));
    assert!(refused_draft(" 12"));
    assert!(refused_draft("12b"));
    assert!(!refused_draft("+12"));
    assert!(!confirmed_number_text("+12"));
    assert!(!confirmed_number_text("١٢"));
    assert!(!confirmed_number_text("12\n"));
    assert!(confirmed_number_text("00012"));
}

#[test]
fn slider_wheel_moves_the_page_and_clamps_to_its_scroll_range() {
    let at = scroll_over_slider(50.0, 0.0, 500.0, 27.0, 2.0);
    assert!((at - 68.0).abs() < 1e-10);
    assert_eq!(scroll_over_slider(50.0, 10.0, 500.0, 27.0, -20.0), 10.0);
    assert_eq!(scroll_over_slider(490.0, 0.0, 500.0, 27.0, 10.0), 473.0);
}

#[test]
fn activation_and_release_commit_without_using_intermediate_input() {
    assert_eq!(entry_text(false, || panic!("a draft is not read")), None);
    assert_eq!(
        entry_text(true, || "confirmed".to_owned()),
        Some(Edit::Text("confirmed".to_owned()))
    );
    assert!(!commits_slider(true));
    assert!(commits_slider(false));
    assert!(number_slider_visible(false));
    assert!(!number_slider_visible(true));
    assert_eq!(main_count_width(301.0), 150.5);
}
