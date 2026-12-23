// SPDX-License-Identifier: GPL-3.0-or-later
//! Each direction starts at navigation with no evidence from the previous pass.

use tessera_ui_test_support::test_support::tab_walk::PageVisit;

#[test]
fn a_page_without_a_stop_fails_even_when_search_and_footer_receive_focus() {
    let mut visit = PageVisit::default();
    assert!(!visit.entered());
    for in_page in [false, false] {
        visit.observe(in_page);
    }
    assert!(!visit.entered());
}

#[test]
fn only_the_direction_that_reached_page_content_passes() {
    let mut forward = PageVisit::default();
    for in_page in [false, true, false] {
        forward.observe(in_page);
    }
    assert!(forward.entered());
    let mut reverse = PageVisit::default();
    reverse.observe(false);
    assert!(!reverse.entered());
}
