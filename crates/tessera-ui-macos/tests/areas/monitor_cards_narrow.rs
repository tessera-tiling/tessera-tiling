// SPDX-License-Identifier: GPL-3.0-or-later
//! The cards of the monitors in a window that is really narrow have the width the core solves for
//! the board they stand on, and that board is narrower than in the wide window.
//!
//! Red when the narrow window keeps the board of the wide one, or when a card does not follow its
//! board. The window is never ordered in.

use std::rc::Rc;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui_macos::shell_for_test;
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

use crate::areas_portrait_picture::monitor_width::{check_cards, model};
use crate::common::cut_text::open_offscreen;

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let boards = SWEPT_WIDTHS.map(|width| {
        let (_harness, window) = open_offscreen(Rc::new(model), &[], width, SectionId::Session);
        let content = window.contentView().expect("the window has content");
        assert!(
            (content.frame().size.width - f64::from(width)).abs() <= 0.5,
            "the window is {:?}, not {width} pt wide",
            content.frame().size
        );
        let shell = shell_for_test().expect("the window is built");
        let tree = shell.page_tree().expect("the page of the areas");
        let board = tree
            .nodes()
            .find(|node| node.kind == NodeKind::AreaBoard)
            .expect("the board of the monitors");
        assert_eq!(board.children.len(), 2, "one card per monitor");
        let cards = [0, 1].map(|at| {
            shell
                .page_view(&board.children[at].id)
                .expect("the card of a monitor")
        });
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let stands_on = unsafe { cards[0].superview() }.expect("the card stands on the board");
        let room = stands_on.bounds().size.width;
        let widths = cards.map(|card| card.alignmentRectForFrame(card.frame()).size.width);
        println!("window {width}: board {room}, cards {widths:?}");
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        check_cards(room as u32, widths);
        room
    });
    assert!(
        boards[0] < f64::from(SWEPT_WIDTHS[0]) && boards[0] < boards[1],
        "the board of the narrow window is not narrower: {boards:?}"
    );
}
