// SPDX-License-Identifier: GPL-3.0-or-later
//! Measuring nodes: axes, alignment, padding, row forms and the sidebar width.

use super::*;

pub(super) const fn axis_of(layout: &LayoutSpec, compact: bool) -> Axis {
    if compact && matches!(layout.compact, Compact::Stack) {
        Axis::Vertical
    } else {
        layout.axis
    }
}

/// The space between the children in the form (`compact` or wide): the compact form brings the
/// text of a row and its control closer.
pub(super) const fn gap_of(layout: &LayoutSpec, compact: bool) -> Option<Spacing> {
    match layout.gap {
        Some(Spacing::Row) if compact => Some(Spacing::RowCompact),
        gap => gap,
    }
}

pub(super) const fn align_of(layout: &LayoutSpec, compact: bool) -> Align {
    if compact && matches!(layout.compact, Compact::Stack) {
        Align::Stretch
    } else {
        layout.align
    }
}

/// Whether a flow aligned by `align` stretches `kind` across its cross axis: a button in a stack
/// keeps its own width, a row picture keeps its grid, and a full span always fills.
pub const fn stretches_across(align: Align, axis: Axis, kind: NodeKind, span: Span) -> bool {
    matches!(span, Span::Full)
        || (matches!(align, Align::Stretch)
            && !matches!(kind, NodeKind::Diagram)
            && !(matches!(axis, Axis::Vertical) && matches!(kind, NodeKind::Button)))
}

/// The width a box of a named width keeps across a vertical stack (the box of a number in a
/// stacked row): its size names that width, which says nothing of the extent along the stack.
pub(super) fn named_across(node: &TreeNode, axis: Axis) -> Option<Measure> {
    match node.layout.size {
        SizeRule::Metric(measure)
            if axis == Axis::Vertical
                && measure.axis() == Some(Axis::Horizontal)
                && matches!(node.kind, NodeKind::Entry | NodeKind::Number)
                && node.layout.span != Span::Full =>
        {
            Some(measure)
        }
        _ => None,
    }
}

/// The padding of a node of `layout` and `look`: the box of its drawn look first, as `solve`
/// reads it.
pub(super) const fn pad_of(
    layout: &LayoutSpec,
    look: Look,
    compact: bool,
    drawn: &DrawnValues,
) -> Option<Inset> {
    // A node in a card of its own holds what a card holds; the header of a fold is the
    // library's own row, so only its body is inset, across.
    if let Look::Carded = look {
        return Some(Inset::Drawn {
            top: 0,
            // The rows of a fold body pad themselves, so the body spans the card.
            inline: if layout.header.is_some() {
                0
            } else {
                drawn.card.padding_inline
            },
            block: if layout.header.is_some() {
                0
            } else {
                drawn.card.padding_block
            },
        });
    }
    if let Some(boxed) = drawn.look_box(look) {
        return Some(Inset::Drawn {
            inline: boxed.padding_inline,
            block: boxed.padding_block,
            top: drawn.look_top(look),
        });
    }
    match layout.pad {
        None => None,
        Some(_) if !compact && matches!(layout.compact, Compact::Indent) => None,
        Some(name) if matches!(layout.compact, Compact::Indent) => Some(Inset::Start(name)),
        Some(_) if compact && matches!(layout.compact, Compact::Inset) => {
            Some(Inset::Metric(Measure::CompactInset))
        }
        Some(_) if matches!(layout.region, Region::Sidebar) => {
            Some(Inset::Metric(Measure::SidebarInset))
        }
        Some(name) => Some(Inset::Space(name)),
    }
}

/// Whether the form (`compact` or wide) shows `node`; a node it does not show, and everything
/// under it, has no place there. The one rule the resolver and the realizers share.
pub const fn shown(node: &TreeNode, compact: bool) -> bool {
    match node.layout.compact {
        Compact::Hide => !compact,
        Compact::Only => compact,
        Compact::Keep | Compact::Stack | Compact::Wrap | Compact::Inset | Compact::Indent => true,
    }
}

/// Whether the text of a node of `kind` is the name of its own native object when the node
/// declares no accessible name. A footer only hosts the buttons that carry the text, so its box
/// takes a name only from `accessible_name`. The one rule the realizers and the conformance
/// check share.
pub const fn names_itself(kind: NodeKind) -> bool {
    !matches!(kind, NodeKind::Footer)
}

/// Whether the children of `node` have a place: the body of a fold shows only while the fold
/// is open, so a closed fold is its header alone. The one rule the solver and the realizers
/// share, beside [`shown`].
pub const fn body_shown(node: &TreeNode) -> bool {
    !matches!(node.kind, NodeKind::Fold) || matches!(node.state, NodeState::Checked(true))
}

/// Whether the children of a node of `layout` go on lines in the form (`compact` or wide). A
/// flow that stacks has no lines: the compact form puts one child under the other.
pub const fn wraps(layout: &LayoutSpec, compact: bool) -> bool {
    (layout.wrap || compact && matches!(layout.compact, Compact::Wrap))
        && matches!(axis_of(layout, compact), Axis::Horizontal)
}

/// Whether the children of a node of `layout` share its main extent in the form (`compact` or
/// wide): a part ([`SizeRule::Fill`], [`SizeRule::Fraction`]) takes its share of what the
/// others leave. A stacked row puts one child under the other, each at its own height, and a
/// flow that wraps gives each line its own, so there a part keeps its natural size. [`solve`]
/// and the [`ContainerHint`] a library reads both answer with this rule.
pub const fn shares_extent(layout: &LayoutSpec, compact: bool) -> bool {
    !(compact && matches!(layout.compact, Compact::Stack)) && !wraps(layout, compact)
}

/// Whether the child `id` of `kind` is a line the titled row `row` says under its title: its
/// description, the reason one of its controls is off, the collision of its shortcut, the reason its last edit was refused. They stand
/// under the title, one column with it, before the parts that trail. The one rule [`solve`] and
/// a library that lays the row out natively read.
pub fn describes_row(row: &NodeId, id: &NodeId, kind: NodeKind) -> bool {
    kind == NodeKind::Note
        && ["description", "reason", "conflict", "refusal"]
            .into_iter()
            .any(|name| *id == row.child(name))
}

/// The room before the words of a node of `kind` with `symbol` for the sign of its severity and the gap after it: a note
/// with a level's symbol says why something was refused, and the sign stands before its first
/// word. 0 for any other node. [`solve`] wraps the words in what is left.
pub fn sign_room(kind: NodeKind, symbol: Option<Symbol>, table: &impl TranslationTable) -> u32 {
    if kind == NodeKind::Note && matches!(symbol, Some(Symbol::Level(_))) {
        table.metric(Measure::IconSide) + table.spacing(Spacing::Tight)
    } else {
        0
    }
}

/// The size rule of `node` once it is known whether a description stands under its title: a
/// `ListRow` with none is one line, [`Measure::SingleRowHeight`], where the rule of the kind
/// holds the title and the description. A row that carries a description is as tall as the
/// content the core resolved, [`Measure::DescribedRowHeight`], so the rule never overrides it
/// and a note that takes more lines raises the row above it. A library reads it through
/// [`placed_layout`] or the layout of its resolved node and never looks at the text of the row.
pub fn row_size(node: &TreeNode) -> SizeRule {
    let described = node
        .children
        .iter()
        .any(|child| describes_row(&node.id, &child.id, child.kind));
    match node.layout.size {
        SizeRule::AtLeast(Measure::MinRowHeight) if node.kind == NodeKind::ListRow && described => {
            SizeRule::AtLeast(Measure::DescribedRowHeight)
        }
        SizeRule::AtLeast(Measure::MinRowHeight) if node.kind == NodeKind::ListRow => {
            SizeRule::AtLeast(Measure::SingleRowHeight)
        }
        size => size,
    }
}

/// The width of the box of a number that stands as the plain value of its row, beside the row's
/// own title and note (the resize step); `None` for any other node. A library draws that box at
/// this width, as a plain number box and never as a row of its own, and never reads the size rule.
pub fn value_box_width(kind: NodeKind, layout: &LayoutSpec) -> Option<Measure> {
    match (kind, layout.size) {
        (NodeKind::Number, SizeRule::Metric(width @ Measure::NumberBoxWidth)) => Some(width),
        _ => None,
    }
}

pub(super) fn size_along(node: &TreeNode, axis: Axis) -> SizeRule {
    let size = row_size(node);
    if node.layout.region == Region::Content {
        size.along(axis)
    } else {
        size
    }
}

/// The container a node's children go in, in the compact form or not, with the measures
/// `drawn` gives a node of a drawn look.
pub const fn container_hints(node: &TreeNode, compact: bool, drawn: &DrawnValues) -> ContainerHint {
    let mut hint = container_form(&node.layout, node.look, compact, drawn);
    if matches!(node.kind, NodeKind::ListRow) && hint.pad.is_none() {
        // A boxed row is a card of its own, so it holds what a card holds; any other
        // row pads itself with the row pad.
        let (inline, block) = match node.look {
            Look::Boxed => (drawn.card.padding_inline, drawn.card.padding_block),
            _ => {
                let row = DrawnValues::list_row();
                (row.padding.inline, row.padding.block)
            }
        };
        hint.pad = Some(Inset::Drawn {
            inline,
            block,
            top: 0,
        });
    }
    hint
}

/// The container of a node of `layout` and `look` in the form (`compact` or wide): what
/// [`container_hints`] answers, for a library that holds the resolved node and lays its
/// children out again when the form changes.
pub const fn container_form(
    layout: &LayoutSpec,
    look: Look,
    compact: bool,
    drawn: &DrawnValues,
) -> ContainerHint {
    let boxed = drawn.look_box(look);
    let axis = axis_of(layout, compact);
    ContainerHint {
        axis,
        align: align_of(layout, compact),
        gap: gap_of(layout, compact),
        drawn_gap: match boxed {
            // The gap of a status banner's look stands between its glyph, text and button along
            // the row; the lines of a stacked status banner stand the gap it declares.
            Some(_) if matches!(look, Look::StatusBanner) && matches!(axis, Axis::Vertical) => None,
            Some(boxed) => boxed.gap,
            None => None,
        },
        pad: pad_of(layout, look, compact, drawn),
        min_height: match boxed {
            Some(boxed) => boxed.min_height,
            None => None,
        },
        wrap: wraps(layout, compact),
        max_children_per_line: layout.max_children_per_line,
        line_gap: layout.line_gap,
        shares: shares_extent(layout, compact),
        columns: layout.columns,
        trail: layout.trail,
        buttons: layout.buttons,
        grid: layout.grid,
        title_gap: layout.title_gap,
        flush: layout.flush,
        pad_name: layout.pad,
    }
}

/// How `node` stands among its siblings in the form (`compact` or wide), every name resolved
/// through `table` and `drawn`.
pub fn child_hints(
    node: &TreeNode,
    compact: bool,
    table: &impl TranslationTable,
    drawn: &DrawnValues,
) -> ChildHint {
    let layout = &node.layout;
    ChildHint {
        min_width: layout.min_width.map(|name| table.metric(name)),
        max_width: layout.max_width.map(|name| table.metric(name)),
        min_height: drawn
            .look_box(node.look)
            .and_then(|boxed| boxed.min_height)
            .or(layout.min_height.map(|name| table.metric(name))),
        divider: divider_space(node, table, drawn),
        text_size: layout.text.map(|name| table.text(name)),
        note_inset: layout.note_inset.map(|name| table.metric(name)),
        ..child_form(layout, compact)
    }
}

/// How a node of `layout` stands among its siblings in the form (`compact` or wide), for a
/// library whose table of native values is not Rust (QML) and so gives the names their values
/// itself: what [`child_hints`] answers, with the measures a table resolves (`min_width`,
/// `max_width`, `min_height`, `text_size`, `note_inset`) unset, `divider` 0, and the names
/// in `min_height_name` and `max_width_name`.
pub const fn child_form(layout: &LayoutSpec, compact: bool) -> ChildHint {
    ChildHint {
        span: layout.span,
        own_line: compact && matches!(layout.span_compact, Span::Full),
        min_width: None,
        max_width: None,
        min_height: None,
        max_height: match layout.max_height {
            Some(height) => Some(height),
            None if compact => layout.compact_max_height,
            None => None,
        },
        lines: layout.lines,
        text_align: layout.text_align_in(compact),
        hang: layout.hang,
        compact: layout.compact,
        divider: 0,
        before_title: layout.before_title,
        keeps_with_previous: layout.keeps_with_previous,
        can_break_before: layout.can_break_before,
        inline_run: layout.inline_run,
        text_size: None,
        weight: layout.weight,
        anchor: layout.anchor,
        form_span: layout.span_in(compact),
        size: layout.size,
        wrap_at: layout.wrap_at,
        overlay: matches!(layout.region, Region::Overlay),
        ink: layout.ink,
        note_inset: None,
        selected_fill: layout.selected_fill,
        text: layout.text,
        lead: layout.lead,
        scrolls: layout.scrolls,
        sticky: layout.sticky,
        centered: layout.centered,
        compact_max_height: layout.compact_max_height,
        min_height_name: layout.min_height,
        max_width_name: layout.max_width,
        region: layout.region,
        ruled: layout.divider,
        divider_pad: layout.divider_pad,
        min_width_name: layout.min_width,
        note_inset_name: layout.note_inset,
        wraps: layout.wrap,
        title_inset: layout.title_inset,
        buttons_beside: layout.buttons_beside,
        bar: layout.bar,
        give_way: layout.give_way,
        keeps_widest: layout.keeps_widest,
        header: layout.header,
        one_line: matches!(layout.lines, Some(NonZeroU8::MIN)),
        shared_extent: layout.shared_extent,
    }
}

/// The width of a row below which it turns vertical in the wide form, its title above its
/// parts: the one value [`solve`] and a library that lays the row out natively both use, so
/// the library decides no width of its own. Only a titled [`NodeKind::ListRow`] that wraps
/// ([`LayoutSpec::wrap`]) has one, and only while a part is a number, whose side-by-side width
/// ([`NumberState::side_by_side_width`](super::super::component::NumberState::side_by_side_width))
/// is the title, the knob and the box on one line, and the row's side pads on both sides of it.
/// A row narrower than it puts them on the next line, as the compact form always does; a row as
/// wide as it, or wider, keeps one line.
pub fn stack_width(node: &TreeNode, table: &impl TranslationTable) -> Option<u32> {
    if node.kind != NodeKind::ListRow || node.text.is_none() || !node.layout.wrap {
        return None;
    }
    node.children.iter().find_map(|child| match &child.state {
        NodeState::Number(number) if child.kind == NodeKind::Number => {
            Some(number.side_by_side_width(table) + 2 * DrawnValues::list_row().padding.inline)
        }
        _ => None,
    })
}

/// How a row places its title and its parts at the width it has: the one answer [`solve`] and a
/// library that lays the row out natively both take, so the library decides none of it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RowForm {
    /// One part under the other, the title first: no title column, no gap after the title.
    Stacked,
    /// One line with a title column and the parts in the columns of the table.
    Columns(Columns),
    /// One line; the title keeps the lead and takes the room the parts leave, which trail.
    Trailing,
    /// One line; the parts follow the title at their own size, and a row with no title leads
    /// with them.
    Leading,
}

/// The form of a row whose flow runs along `axis`, with the `layout` it declares, `width` wide.
/// `stack_under` is its [`stack_width`], when it has one: under it the row turns vertical.
pub fn row_form(axis: Axis, layout: &LayoutSpec, stack_under: Option<u32>, width: u32) -> RowForm {
    if axis != Axis::Horizontal || stack_under.is_some_and(|least| width < least) {
        RowForm::Stacked
    } else if let Some(columns) = layout.columns {
        RowForm::Columns(columns)
    } else if layout.trail {
        RowForm::Trailing
    } else {
        RowForm::Leading
    }
}

/// The width the sidebar column of `window` takes, in logical pixels, for the widest page name
/// (`widest_page`) and the widest group header (`widest_header`), each measured by the library
/// as one line. A page row adds its inset at both sides, its icon and the gap after it; a
/// header adds its inset at both sides. The column takes the widest of them, never under the
/// width the window declares ([`LayoutSpec::sidebar_width`]) and never over that width grown
/// by [`LayoutSpec::sidebar_max_percent`]; a longer name wraps inside it. A library sets the
/// column to this width and keeps no growth rule of its own.
pub fn sidebar_width(
    window: &LayoutSpec,
    table: &impl TranslationTable,
    widest_page: u32,
    widest_header: u32,
) -> u32 {
    let metric = |name| table.metric(name);
    let inset = metric(Measure::SidebarRowInset).saturating_mul(2);
    let least = window.sidebar_width.map_or(0, metric);
    let page = widest_page
        .saturating_add(inset)
        .saturating_add(metric(Measure::NavIconSize))
        .saturating_add(metric(Measure::SidebarIconGap));
    let wanted = page.max(widest_header.saturating_add(inset)).max(least);
    window.sidebar_max_percent.map_or(wanted, |percent| {
        let most = u64::from(least) * u64::from(metric(percent)) / 100;
        wanted
            .min(u32::try_from(most).unwrap_or(u32::MAX))
            .max(least)
    })
}

/// Resolves `tree` to one [`Frame`] per node it lays out, in tree order. A node the compact
/// form hides, and everything under it, has none. The form is the viewport's.
///
/// `drawn` is what the libraries draw with: a card is padded and margined by it, as the
/// [`ResolvedNode`](super::super::factory::ResolvedNode) of the same realization says.
///
/// `measure` is the one thing the library gives: the intrinsic size of a leaf node when it
/// has at most the width it is given, scaled and wrapped as the system does.
pub fn solve(
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    direction: Direction,
    drawn: &DrawnValues,
    measure: impl Fn(&TreeNode, u32) -> Size,
) -> Vec<Frame> {
    solve_with_last_lines(tree, table, viewport, direction, drawn, measure, &|_, _| {
        None
    })
}

/// [`solve`], with `last_line` giving the last line a wrapping text node takes at a width, as
/// the library breaks it: a child that runs on in that line ([`LayoutSpec::inline_run`])
/// stands after it ([`inline_run`]). Where it gives none, the child flows as any other.
pub fn solve_with_last_lines(
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    direction: Direction,
    drawn: &DrawnValues,
    measure: impl Fn(&TreeNode, u32) -> Size,
    last_line: &dyn Fn(&TreeNode, u32) -> Option<Size>,
) -> Vec<Frame> {
    let insets = note_insets(tree, table, viewport.compact);
    let shared = shared_peers(tree, viewport.compact);
    let solver = Solver {
        table,
        drawn,
        measure: &measure,
        last_line: &|node, width| node.text.as_ref().and_then(|_| last_line(node, width)),
        compact: viewport.compact,
        turned: None,
        insets: &insets,
        shared: &shared,
    };
    let mut frames = Vec::new();
    let root = Rect {
        x: 0,
        y: 0,
        width: viewport.size.width,
        height: viewport.size.height,
    };
    solver.place(tree.root(), root, &mut frames);

    let order: std::collections::HashMap<&NodeId, usize> = tree
        .nodes()
        .enumerate()
        .map(|(index, node)| (&node.id, index))
        .collect();
    frames.sort_by_key(|frame| order[&frame.id]);

    if direction == Direction::Rtl {
        for frame in &mut frames {
            frame.rect.x = viewport.size.width.saturating_sub(frame.rect.right());
        }
    }
    frames
}

/// The least width the core gives one column of the grid `grid` of `tree` in `room` px
/// ([`grid_columns`] takes it as its `minimum`), or `None` when `grid` declares no grid. A
/// library that lays the grid out with a native flow box asks it with its own `measure`, so its
/// columns are the ones [`solve`] gives.
pub fn grid_track(
    tree: &Tree,
    grid: &TreeNode,
    table: &impl TranslationTable,
    compact: bool,
    drawn: &DrawnValues,
    measure: impl Fn(&TreeNode, u32) -> Size,
    room: u32,
) -> Option<u32> {
    let insets = note_insets(tree, table, compact);
    let shared = shared_peers(tree, compact);
    let solver = Solver {
        table,
        drawn,
        measure: &measure,
        last_line: &|_, _| None,
        compact,
        turned: None,
        insets: &insets,
        shared: &shared,
    };
    let (minimum, _) = solver.flow(grid).grid?;
    Some(solver.grid_track(&solver.sections(grid).content, minimum, room))
}

/// For each node that declares a [`SharedExtent`], the nodes at its place in the siblings of
/// its parent that declare one too, itself among them. Siblings the `compact` form stacks share
/// nothing: they no longer stand beside each other.
pub fn shared_peers(
    tree: &Tree,
    compact: bool,
) -> std::collections::HashMap<NodeId, Vec<&TreeNode>> {
    let mut peers = std::collections::HashMap::new();
    for group in shared_groups(tree.root(), compact) {
        for part in &group {
            peers.insert(part.id.clone(), group.clone());
        }
    }
    peers
}

/// Each shared set once, for providers that paint a subtree and need one measurement per set.
pub fn shared_groups(root: &TreeNode, compact: bool) -> impl Iterator<Item = Vec<&TreeNode>> {
    root.nodes()
        .filter(move |node| !(compact && node.layout.compact == Compact::Stack))
        .flat_map(|node| {
            let mut places: std::collections::BTreeMap<usize, Vec<&TreeNode>> =
                std::collections::BTreeMap::new();
            for sibling in &node.children {
                for (place, part) in sibling.children.iter().enumerate() {
                    if part.layout.shared_extent.is_some() {
                        places.entry(place).or_default().push(part);
                    }
                }
            }
            places.into_values().filter(|group| group.len() > 1)
        })
}

/// The inset of each note that stands in by one, in px: the line under the title of a radio
/// starts under the title, past the round control. Only a stack of lines honours it.
pub(super) fn note_insets(
    tree: &Tree,
    table: &impl TranslationTable,
    compact: bool,
) -> std::collections::HashMap<NodeId, u32> {
    let mut insets = std::collections::HashMap::new();
    for parent in tree.nodes() {
        for (index, child) in parent.children.iter().enumerate() {
            if child.kind != NodeKind::Note {
                continue;
            }
            if let Some(inset) = placed_layout(parent, index, compact).note_inset {
                insets.insert(child.id.clone(), table.metric(inset));
            }
        }
    }
    insets
}

/// Whether the columns of a table row fit `room`, the width inside the row's padding: the
/// title column ([`Columns::title_width`]), then `parts` cells, each at least `widest_part`
/// wide, `gap` apart and `gap` after the title. The library measures `widest_part` (the
/// widest cell of the table in the wide form) and the room; a table whose columns do not fit
/// takes its compact form. The one rule [`solve`] and a library that lays the table out
/// natively both take.
pub fn columns_fit(columns: Columns, parts: usize, gap: u32, room: u32, widest_part: u32) -> bool {
    let parts = u32::try_from(parts).unwrap_or(u32::MAX);
    let title = columns.title_width(room, parts, gap);
    room.checked_sub(parts.saturating_mul(gap))
        .and_then(|left| left.checked_sub(title))
        .is_some_and(|left| left >= parts.saturating_mul(widest_part))
}
