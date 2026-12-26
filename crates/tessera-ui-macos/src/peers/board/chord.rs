// SPDX-License-Identifier: GPL-3.0-or-later
//! The reorder hint keeps its first key combination on one line.

use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{
    FlowCards, Rect, Size, TranslationTable, child_form, flow_frames_with_last_lines,
};

/// The frames of the cards of a board. The core knows only the first key of the reorder hint as
/// part of its text, so the line could break before the "+": the key, the "+" and the arrow are
/// measured as one word here, and each gets its own frame back.
pub(super) fn board_frames(
    spec: FlowCards<'_>,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    width: u32,
    measure: impl Fn(usize, u32) -> Size,
    last: impl Fn(usize, u32) -> Option<Size>,
) -> Vec<Rect> {
    let cards = spec.cards;
    // The parts of the reorder hint: text, key, "+", arrow, word, arrow, text.
    if cards.len() != 7
        || !child_form(&cards[1].layout, false).inline_run
        || cards.iter().any(|card| card.kind != NodeKind::Info)
    {
        return flow_frames_with_last_lines(spec, table, drawn, width, measure, last);
    }
    let keys = [1, 2, 3].map(|i| measure(i, width));
    let chord = Size {
        width: keys.iter().map(|key| key.width).sum(),
        height: keys.iter().map(|key| key.height).max().unwrap_or_default(),
    };
    let mut grouped = cards.to_vec();
    grouped.drain(2..4);
    let flow = FlowCards {
        cards: &grouped,
        ..spec
    };
    let original = |i| if i < 2 { i } else { i + 2 };
    let needs = |i, room| match i {
        1 => chord,
        _ => measure(original(i), room),
    };
    let line = |i, room| last(original(i), room);
    let mut frames = flow_frames_with_last_lines(flow, table, drawn, width, needs, line);
    let Rect { mut x, y, .. } = frames[1];
    let parts = keys.map(|Size { width, height }| {
        let y = y + (chord.height - height) / 2;
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        x += width;
        rect
    });
    frames.splice(1..2, parts);
    frames
}
