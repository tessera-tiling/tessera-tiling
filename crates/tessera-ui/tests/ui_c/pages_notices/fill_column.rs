// SPDX-License-Identifier: GPL-3.0-or-later
//! Banner captions keep their measured heights while filling their text column.

use super::{
    BUTTON, Direction, DrawnValues, Failure, NodeKind, Size, Table, Text, TranslationTable,
    Viewport, WINDOW_HEIGHT, WINDOW_WIDTH, content, failure_band, rect_of, solve, text, tree_of,
    two_lines,
};
use tessera_ui_test_support::assert_eq;

pub(super) fn failure_details_fill_the_available_text_column() {
    let band = failure_band(
        &content(),
        &Failure {
            title: Some(text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED)),
            lines: two_lines().to_vec(),
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );
    let column = band.children[0].id.clone();
    let ids = [
        band.children[0].children[1].id.clone(),
        band.children[0].children[2].id.clone(),
    ];
    let heights = [20, 40];
    let tree = tree_of([band], vec![]);
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: WINDOW_WIDTH,
                height: WINDOW_HEIGHT,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let (width, height) = if node.kind == NodeKind::Button {
                (BUTTON.width, BUTTON.height)
            } else {
                let height = if node.id == ids[0] {
                    heights[0]
                } else if node.id == ids[1] {
                    heights[1]
                } else {
                    Table.text(Text::Body)
                };
                (160, height)
            };
            Size {
                width: width.min(limit),
                height,
            }
        },
    );
    let column = rect_of(&frames, &column);
    let [first, second] = ids.map(|id| rect_of(&frames, &id));
    assert!(column.width > 0, "the text column has a width");
    for (detail, height) in [first, second].into_iter().zip(heights) {
        assert_eq!(detail.x, column.x, "a caption starts with its column");
        assert_eq!(detail.width, column.width, "a caption fills its column");
        assert_eq!(detail.height, height, "a caption keeps its measured height");
    }
    assert!(
        second.y >= first.y + first.height,
        "the caption frames overlap: {first:?}, {second:?}"
    );
}
