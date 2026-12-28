// SPDX-License-Identifier: GPL-3.0-or-later
//! Measured shortcut groups move as a unit when they fit on one line.

use super::*;

/// The width a group needs on a line, rather than the width of its first child.
/// A declared break of an oversized group starts a new group segment.
pub fn kept_group_width(
    widths: &[u32],
    at: usize,
    gap: u32,
    joined: impl Fn(usize) -> bool,
    breaks: &[usize],
) -> Option<u32> {
    let end = (at + 1..widths.len())
        .find(|next| !joined(*next))
        .unwrap_or(widths.len());
    let end = if let Ok(point) = breaks.binary_search(&at) {
        breaks.get(point + 1).map_or(end, |next| end.min(*next))
    } else {
        end
    };
    let following = end - at - 1;
    (joined(at) || following > 0)
        .then(|| widths[at..end].iter().sum::<u32>() + gap * following as u32)
}

/// Lay out a board whose reorder hint keeps the first key combination together, including
/// when it runs on in the last line of a sentence. All other boards use their regular flow.
pub fn flow_frames_with_chord(
    spec: FlowCards<'_>,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    width: u32,
    measure: impl Fn(usize, u32) -> Size,
    last: impl Fn(usize, u32) -> Option<Size>,
) -> Vec<Rect> {
    let cards = spec.cards;
    // The neutral reorder hint declares: text, key, join, arrow, word, arrow, text.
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
    let original = |i| if i < 2 { i } else { i + 2 };
    let grouped: [FlowCard; 5] = std::array::from_fn(|i| cards[original(i)]);
    let flow = FlowCards {
        cards: &grouped,
        ..spec
    };
    let needs = |i, room| match i {
        1 => chord,
        _ => measure(original(i), room),
    };
    let line = |i, room| last(original(i), room);
    let mut frames = flow_frames_with_last_lines(flow, table, drawn, width, needs, line);
    let Rect { mut x, y, .. } = frames[1];
    let parts = keys.map(|Size { width, height }| {
        let rect = Rect {
            x,
            y: y + (chord.height - height) / 2,
            width,
            height,
        };
        x += width;
        rect
    });
    frames.splice(1..2, parts);
    frames
}
