// SPDX-License-Identifier: GPL-3.0-or-later
//! Page flow: cards, dividers, the board space and the frames of flowed cards.

use super::*;

/// Whether a node of `look` is a group drawn on the card surface (the test of the rules,
/// `.tester`): it is a card to the eye, though no press is its own.
pub const fn draws_card(look: Look) -> bool {
    matches!(look, Look::Tester)
}

/// The margin between a card, a group drawn on the card surface ([`draws_card`]) or a banner
/// and the room its container gives it (the `margin` of [`DrawnValues::card`] and of [`DrawnValues::banner`]):
/// outside the frame, on every side. None for any other node.
pub const fn margin_of(node: &TreeNode, drawn: &DrawnValues) -> u32 {
    match node.kind {
        _ if node.layout.flush => 0,
        // `.empty` is a block of the list, not a card inside it: it spans the list.
        NodeKind::Card if matches!(node.look, Look::EmptyList) => 0,
        NodeKind::Card => drawn.card.margin,
        NodeKind::Banner => drawn.banner.margin,
        _ if draws_card(node.look) => drawn.card.margin,
        _ => 0,
    }
}

/// Whether the last thing `node` holds is a bare card or list, which keeps no margin under it
/// (`.list`), not a titled group (`.group { margin-bottom: 22px }`), a note or a banner.
pub fn ends_in_list(node: &TreeNode) -> bool {
    match node.children.last() {
        Some(last) if matches!(last.kind, NodeKind::Card | NodeKind::List) => last.layout.flush,
        Some(last) if last.kind == NodeKind::Group && last.heading.is_none() => ends_in_list(last),
        _ => false,
    }
}

/// The space a `page` keeps under its last row (`.page { padding-bottom: 90px }`): the tail,
/// past the margin of the titled group that ends it (`.group { margin-bottom: 22px }`); a bare
/// list that ends it keeps no margin (`.list`). The wide and the compact form alike.
pub fn page_foot(page: &TreeNode) -> u32 {
    let margin = if ends_in_list(page) {
        0
    } else {
        DesignValues::spacing(Spacing::Group)
    };
    margin + DesignValues::PAGE_TAIL
}

/// The space the line above `child` takes ([`LayoutSpec::divider`]): one hairline and the
/// space under it, where the child is not the first of its parent. The caller only asks for a
/// child that has one before it. A child whose look keeps the line inside its own box
/// ([`DrawnValues::look_top`]) takes none here: the box measures it.
pub fn divider_space(child: &TreeNode, table: &impl TranslationTable, drawn: &DrawnValues) -> u32 {
    line_space(&child.layout, child.look, table, drawn)
}

fn line_space(
    layout: &LayoutSpec,
    look: Look,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
) -> u32 {
    if drawn.look_top(look) > 0 {
        0
    } else if layout.divider && stands_in_a_card(look, table) {
        table.spacing(Spacing::Tight)
    } else if layout.divider {
        table.metric(Measure::Hairline) + layout.divider_pad.map_or(0, |name| table.spacing(name))
    } else {
        0
    }
}

/// Whether a row of `look` is a card of its own, so a gap and no line sets it apart.
fn stands_in_a_card(look: Look, table: &impl TranslationTable) -> bool {
    matches!(look, Look::FormRow | Look::ReadRow) && table.row_cards()
}

/// Where a library that paints at solved frames draws the line above a node at `frame`
/// ([`LayoutSpec::divider`]): as wide as the node, at the top of its [`divider_space`]. None
/// for a node without a line and for one with no part of its parent `above` it.
pub fn divider_frame(
    (layout, look): (&LayoutSpec, Look),
    frame: Rect,
    above: bool,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
) -> Option<Rect> {
    (above && layout.divider && !stands_in_a_card(look, table)).then(|| Rect {
        y: frame
            .y
            .saturating_sub(line_space(layout, look, table, drawn)),
        height: table.metric(Measure::Hairline),
        ..frame
    })
}

/// The space a board of cards keeps: what a library with a native flow of cards sets from it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BoardSpace {
    /// Between two cards of a line and between two lines, frame to frame: the gap of the board
    /// and the margin of the card at both its sides.
    pub between: u32,
    /// Around the cards, outside their frames: the margin of a card.
    pub inset: u32,
}

/// The space the board `node` keeps for its cards, as [`solve`] places them.
pub fn board_space(
    node: &TreeNode,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
) -> BoardSpace {
    let inset = node
        .children
        .first()
        .map_or(0, |child| margin_of(child, drawn));
    let gap = node.layout.gap.map_or(0, |name| table.spacing(name));
    BoardSpace {
        between: gap + 2 * inset,
        inset,
    }
}

/// The indices at which a kept run wider than `room` may start another line. `joined(index)`
/// identifies children kept with their predecessor; `can_break_before(index)` grants an
/// exception for an oversized run only.
pub fn flow_break_points(
    widths: &[u32],
    room: u32,
    lead: impl Fn(usize) -> u32,
    joined: impl Fn(usize) -> bool,
    can_break_before: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut points = Vec::new();
    let mut start = 0;
    while start < widths.len() {
        let end = (start + 1..widths.len())
            .find(|index| !joined(*index))
            .unwrap_or(widths.len());
        let kept_width = kept_run_width(widths, start, &lead, &joined);
        if kept_width > room {
            points.extend((start + 1..end).filter(|index| can_break_before(*index)));
        }
        start = end;
    }
    points
}

fn kept_run_width(
    widths: &[u32],
    start: usize,
    lead: &impl Fn(usize) -> u32,
    joined: &impl Fn(usize) -> bool,
) -> u32 {
    let end = (start + 1..widths.len())
        .find(|index| !joined(*index))
        .unwrap_or(widths.len());
    width_between(widths, start, end, lead)
}
fn width_between(widths: &[u32], start: usize, end: usize, lead: &impl Fn(usize) -> u32) -> u32 {
    widths[start..end].iter().sum::<u32>() + (start + 1..end).map(lead).sum::<u32>()
}

/// The runs of children that share a line in a flow that wraps `room` wide. `widths` is the
/// width of each child, `lead(index)` the space before the child at `index` when it does not
/// open a line, and `joined(index)` whether that child keeps with the one before it. A child goes
/// on the next line when it does not fit, and takes with it the children that keep with it.
pub fn flow_lines(
    widths: &[u32],
    room: u32,
    lead: impl Fn(usize) -> u32,
    joined: impl Fn(usize) -> bool,
) -> Vec<Range<usize>> {
    flow_lines_with_breaks(widths, room, lead, joined, |_| false)
}

/// The width of the widest run of children that keep together (`joined`): the least that a part
/// that fills a wrapping line counts with when the line breaks. 0 where no child keeps with the one
/// before it.
pub fn widest_kept_run(
    widths: &[u32],
    lead: impl Fn(usize) -> u32,
    joined: impl Fn(usize) -> bool,
) -> u32 {
    (1..widths.len())
        .filter(|index| joined(*index) && (*index == 1 || !joined(*index - 1)))
        .map(|index| kept_run_width(widths, index - 1, &lead, &joined))
        .max()
        .unwrap_or(0)
}

/// Like [`flow_lines`], allowing `can_break_before(index)` only inside kept runs wider than the
/// full line. A kept run that fits on a line still moves together when it does not fit in the
/// remaining room.
pub fn flow_lines_with_breaks(
    widths: &[u32],
    room: u32,
    lead: impl Fn(usize) -> u32,
    joined: impl Fn(usize) -> bool,
    can_break_before: impl Fn(usize) -> bool,
) -> Vec<Range<usize>> {
    let breaks = flow_break_points(widths, room, &lead, &joined, &can_break_before);
    let mut lines = Vec::new();
    let (mut start, mut used) = (0, 0);
    for (index, width) in widths.iter().enumerate() {
        let before = if index > start { lead(index) } else { 0 };
        let break_before = breaks.binary_search(&index).is_ok();
        let starts_kept_run = !joined(index) || break_before;
        let kept_width = if break_before {
            let run_end = (index + 1..widths.len())
                .find(|at| !joined(*at))
                .unwrap_or(widths.len());
            let end = breaks
                .iter()
                .copied()
                .find(|point| *point > index && *point < run_end)
                .unwrap_or(run_end);
            width_between(widths, index, end, &lead)
        } else {
            kept_run_width(widths, index, &lead, &joined)
        };
        let kept_does_not_fit = starts_kept_run && used + before + kept_width > room;
        if index > start && (used + before + width > room || kept_does_not_fit) {
            let mut cut = index;
            while cut > start && joined(cut) {
                cut -= 1;
            }
            if cut > start {
                lines.push(start..cut);
                start = cut;
                used = widths[cut]
                    + (cut + 1..=index)
                        .map(|at| lead(at) + widths[at])
                        .sum::<u32>();
                continue;
            }
            if let Some(cut) = breaks
                .iter()
                .copied()
                .take_while(|point| *point <= index)
                .filter(|point| *point > start)
                .last()
            {
                lines.push(start..cut);
                start = cut;
                used = widths[cut]
                    + (cut + 1..=index)
                        .map(|at| lead(at) + widths[at])
                        .sum::<u32>();
                continue;
            }
        }
        used += before + width;
    }
    if start < widths.len() {
        lines.push(start..widths.len());
    }
    lines
}

/// The priority at which a child gives up width: a higher value yields sooner.
pub const fn give_way_priority(give_way: GiveWay) -> u8 {
    match give_way {
        GiveWay::Never => 0,
        GiveWay::Late => 1,
        GiveWay::Early => 2,
    }
}

/// Where a child `child` big stands when it runs on in the last line of a wrapping `text`, the
/// last line `last` big and `lead` before the child: its offset from the start of the text's
/// frame. None when the text keeps to one line or the child does not fit after its last line;
/// the child then flows as any other. [`solve`] runs a child on with this rule, and a library
/// that lays the flow out natively calls it.
pub const fn inline_run(text: Size, last: Size, lead: u32, child: Size) -> Option<(u32, u32)> {
    let x = last.width + lead;
    if last.height >= text.height || x + child.width > text.width {
        return None;
    }
    let top = text.height - last.height;
    Some((x, top + last.height.saturating_sub(child.height) / 2))
}

/// One child of a flow as its node declares it: its kind and the layout it asks for.
#[derive(Clone, Copy, Debug)]
pub struct FlowCard {
    pub kind: NodeKind,
    pub layout: LayoutSpec,
}

/// The cards of a flow: the container `hint` that describes it, each card as its node declares
/// it (in the order of the tree), and the `margin` a card keeps outside its rect on every side.
#[derive(Clone, Copy, Debug)]
pub struct FlowCards<'a> {
    pub hint: ContainerHint,
    pub cards: &'a [FlowCard],
    pub margin: u32,
    /// Uniform columns with a named minimum width and maximum column count.
    pub grid: Option<(Measure, u32)>,
}

/// The rect of each card of `spec` in its flow, `width` wide, relative to the flow, as
/// [`solve`] places the children of that flow: where it breaks its lines, the space between
/// cards, how a card stands across its line, and the width a card takes (never under the size
/// rule it declares; a text field that fills the line starts at its least and takes what its
/// line leaves). A card keeps the margin outside its rect on every side. `measure(index, limit)` is the one thing the library gives: the size the
/// card at `index` needs inside its margin when it has at most `limit` wide. A library that
/// lays a flow of cards out natively puts each card at its rect and breaks no line of its own.
pub fn flow_frames(
    spec: FlowCards<'_>,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    width: u32,
    measure: impl Fn(usize, u32) -> Size,
) -> Vec<Rect> {
    flow_frames_with_last_lines(spec, table, drawn, width, measure, |_, _| None)
}

/// Like [`flow_frames`], with the final line of a wrapping label measured at its
/// assigned width. Return `None` for a child without text.
pub fn flow_frames_with_last_lines(
    spec: FlowCards<'_>,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    width: u32,
    measure: impl Fn(usize, u32) -> Size,
    last_line: impl Fn(usize, u32) -> Option<Size>,
) -> Vec<Rect> {
    let FlowCards {
        hint,
        cards: declared,
        margin,
        grid,
    } = spec;
    let count = declared.len();
    let drawn = DrawnValues {
        card: CardValues {
            margin,
            ..drawn.card
        },
        ..*drawn
    };
    let cards: Vec<TreeNode> = (0..count)
        .map(|index| {
            let id = NodeId::root(Surface::Preferences).keyed("card", index.to_string());
            let mut card = TreeNode::new(id, declared[index].kind);
            card.layout = declared[index].layout;
            card
        })
        .collect();
    let by_index = |node: &TreeNode, limit: u32| {
        let index = cards.iter().position(|card| std::ptr::eq(card, node));
        measure(index.unwrap_or_default(), limit)
    };
    let solver = Solver {
        table,
        drawn: &drawn,
        measure: &by_index,
        last_line: &|node, width| {
            let index = cards.iter().position(|card| std::ptr::eq(card, node))?;
            last_line(index, width)
        },
        compact: false,
        turned: None,
        insets: &std::collections::HashMap::new(),
        shared: &std::collections::HashMap::new(),
    };
    let flow = Flow {
        axis: hint.axis,
        gap: hint.resolved_gap(table),
        align: hint.align,
        wrap: hint.wrap,
        line_gap: hint.resolved_line_gap(table),
        shares: hint.shares,
        grid,
        trail: false,
        glyph: 0,
        // A card spans the line only where its layout says so: the library hands a card that
        // spans in the compact form alone `Span::Full`, and `Span::Content` in the wide one.
        full_lines: true,
        buttons_end: false,
        equal: false,
    };
    let children: Vec<&TreeNode> = cards.iter().collect();
    let mut frames = Vec::with_capacity(count);
    // A flow that wraps has no height to share; a column is as tall as its cards need.
    let room = Rect {
        x: 0,
        y: 0,
        width,
        height: u32::MAX,
    }
    .inset_by(Pads::of(hint.pad, table));
    solver.place_flow(&children, room, flow, &mut frames);
    frames.into_iter().map(|frame| frame.rect).collect()
}

/// The space before the child at `index` of `parent` in the flow of its region, in the form
/// (`compact` or wide): its own `lead`, else the `gap` of `parent`, plus the margin of the child
/// and that of the child before it. A card or a failure strip keeps its margin outside its own
/// frame and inside the frame of its parent, on every side, as [`solve`] places it: the space
/// between two siblings grows by the margin of each, and a parent that ends in a card holds
/// that margin at its end. The first child stands in the band under the title of a titled group,
/// which keeps no gap: a flush child keeps the heading gap, any other its lead as
/// [`placed_layout`] gives it, then its margin. Nothing for a node that the form does not show,
/// or an overlay. A library that keeps the space natively sets exactly this and adds none.
pub fn space_before(
    parent: &TreeNode,
    index: usize,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    compact: bool,
) -> u32 {
    let Some(child) = parent.children.get(index) else {
        return 0;
    };
    if !shown(child, compact) || child.layout.region == Region::Overlay {
        return 0;
    }
    if child.layout.page_head && !table.page_head_in_list() {
        return 0;
    }
    let own = margin_of(child, drawn);
    let previous = previous_shown(parent, index, compact)
        .filter(|sibling| table.page_head_in_list() || !sibling.layout.page_head);
    match previous {
        // `.group>h3 { margin: 0 0 8px 2px }`: a flush list keeps the 8 pt the heading leaves; any
        // other first child stands where its placed lead says, past its own margin.
        None if titled(parent) => {
            if child.layout.flush {
                table.spacing(Spacing::Heading)
            } else {
                placed_layout(parent, index, compact)
                    .lead
                    .map_or(0, |name| table.spacing(name))
                    + own
            }
        }
        None if parent.kind == NodeKind::Fold => divider_space(child, table, drawn),
        None => 0,
        Some(previous) => {
            let gap = compact_form_gap(&parent.layout, parent.look, compact, drawn)
                .or(gap_of(&parent.layout, compact));
            let lead = child.layout.lead.or(gap);
            child.layout.lead_frame.map_or_else(
                || lead.map_or(0, |name| table.spacing(name)),
                |role| table.shell_frame(role),
            ) + divider_space(child, table, drawn)
                + own
                + margin_of(previous, drawn)
        }
    }
}

/// The layout of the child at `index` of `parent` once its place is known. A note stands in by
/// the `note_inset` of the control that holds it or names it among the lines that describe it
/// (the line under a radio's title). Under the title of a group (`.group>h3 { margin: 0 0 8px
/// 2px }`) the first part that is not flush keeps the 8 pt heading gap unless it leads with its
/// own, a help line 4 pt (`.group>.hint { margin: -4px 2px 8px }`); every help line stands in
/// like the title. A library places the child by this, not by the node alone. `index` names a
/// child of `parent`.
pub fn placed_layout(parent: &TreeNode, index: usize, compact: bool) -> LayoutSpec {
    let child = &parent.children[index];
    let mut layout = child.layout;
    let axis = axis_of(&parent.layout, compact);
    layout.size = size_along(child, axis);
    // The width a box keeps across a stack is the widest it grows there.
    if let Some(named) = named_across(child, axis) {
        layout.max_width = Some(named);
    }
    layout.beside_symbol = compact
        && parent.layout.compact == Compact::Stack
        && parent.kind == NodeKind::Banner
        && parent.symbol.is_some()
        && child.layout.region == Region::Content
        && parent.text.is_none()
        && matches!(
            child.kind,
            NodeKind::Group | NodeKind::Info | NodeKind::Note
        )
        && shown(child, compact)
        && !parent.children[..index].iter().any(|other| {
            shown(other, compact)
                && other.layout.region == child.layout.region
                && matches!(
                    other.kind,
                    NodeKind::Group | NodeKind::Info | NodeKind::Note
                )
        });
    let note = child.kind == NodeKind::Note;
    if note && layout.note_inset.is_none() {
        layout.note_inset = parent.layout.note_inset.or_else(|| {
            parent
                .children
                .iter()
                .find(|control| control.described_by.contains(&child.id))
                .and_then(|control| control.layout.note_inset)
        });
    }
    // The inset a radio declares is for the line that explains it, not for the radio.
    if !note {
        layout.note_inset = None;
    }
    // A trailing group keeps its title beside its parts, not above them.
    if !titled(parent) || parent.layout.trail {
        return layout;
    }
    if !child.layout.flush && previous_shown(parent, index, compact).is_none() {
        layout.lead = Some(layout.lead.unwrap_or(if note {
            Spacing::Tight
        } else {
            Spacing::Heading
        }));
    }
    if note {
        layout.title_inset = layout.title_inset.or(parent.layout.title_inset);
    }
    layout
}

pub(super) fn titled(node: &TreeNode) -> bool {
    node.kind == NodeKind::Group && node.text.is_some()
}

/// The shown child before the one at `index` in the same region of `parent`.
pub(super) fn previous_shown(parent: &TreeNode, index: usize, compact: bool) -> Option<&TreeNode> {
    let region = parent.children.get(index)?.layout.region;
    parent.children[..index]
        .iter()
        .rev()
        .find(|sibling| shown(sibling, compact) && sibling.layout.region == region)
}

/// Key of a generated answer row. Painters restore declared ids after placing the rows.
pub const ANSWERS_KEY: &str = "answers";

/// Group the direct answer buttons of a dialog after its close button has moved
/// into the header. Each row keeps the declared button alignment, even the last.
pub fn answer_lines(
    root: &mut TreeNode,
    width: u32,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
    measure: impl Fn(&TreeNode, u32) -> u32,
) {
    let hints = container_hints(root, false, drawn);
    if hints.buttons.is_some() {
        let (answers, parts): (Vec<_>, Vec<_>) = std::mem::take(&mut root.children)
            .into_iter()
            .partition(|child| child.kind == NodeKind::Button);
        root.children = parts;
        let spacing = |gap: Option<Spacing>| gap.map_or(0, |name| table.spacing(name));
        let room = width.saturating_sub(2 * spacing(hints.pad_name));
        let widths: Vec<_> = answers.iter().map(|node| measure(node, room)).collect();
        // Each run gets the core's button alignment, including a short final line.
        let lines = flow_lines(
            &widths,
            room,
            |i| spacing(child_form(&answers[i].layout, false).lead.or(hints.gap)),
            |i| answers[i].layout.keeps_with_previous,
        );
        let mut answers = answers.into_iter();
        for line in lines {
            let id = root.id.keyed(ANSWERS_KEY, line.start.to_string());
            let mut row: Vec<_> = answers.by_ref().take(line.len()).collect();
            for answer in &mut row {
                answer.id = answer.id.moved(&root.id, &id).expect("a child of the root");
            }
            root.children.push(
                TreeNode::new(id, NodeKind::Group)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        align: Align::Center,
                        gap: hints.gap,
                        buttons: hints.buttons,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_children(row),
            );
        }
    }
}
