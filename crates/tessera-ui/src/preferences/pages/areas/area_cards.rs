// SPDX-License-Identifier: GPL-3.0-or-later
//! The area cards: their names, destinations and miniatures.

use super::*;

pub(super) fn count(windows: usize) -> TextArg {
    TextArg::Count(i64::try_from(windows).unwrap_or(i64::MAX))
}

pub(super) fn numbered(state: &AreasState, area: u32) -> TextArg {
    let number = state
        .board()
        .iter()
        .position(|(id, _)| *id == area)
        .map_or(i64::from(area), display_ordinal);
    TextArg::Text(
        TextRef::new(tessera_i18n::ids::UI_WORKSPACE_NAME).arg("number", TextArg::Count(number)),
    )
}

pub(super) fn named_area(state: &AreasState, id: u32, name: &str) -> TextArg {
    if !state.moves_to_monitors() && name.trim().is_empty() {
        numbered(state, id)
    } else {
        TextArg::Data(name.to_owned())
    }
}

/// The name of the area `area` of a window, numbered when the list names none.
pub(super) fn area_arg(state: &AreasState, area: u32) -> TextArg {
    state.area_name(area).map_or_else(
        || numbered(state, area),
        |name| named_area(state, area, name),
    )
}

/// The name of the card or destination `id`, numbered when the list names none.
pub(super) fn destination_arg(state: &AreasState, id: u32) -> TextArg {
    state
        .destination_name(id)
        .map_or_else(|| numbered(state, id), |name| named_area(state, id, name))
}

/// The name of the card or destination `id` as a text, numbered when the list names none.
pub(super) fn destination_text(state: &AreasState, id: u32) -> TextRef {
    match destination_arg(state, id) {
        TextArg::Text(numbered) => numbered,
        TextArg::Data(name) => TextRef::verbatim(name),
        TextArg::Count(_) | TextArg::Shortcut(_) | TextArg::Lines(_) => {
            unreachable!("a name is text or data")
        }
    }
}

/// The destinations `ids` offers, each named as the pop-up names it.
pub(super) fn destinations(
    state: &AreasState,
    ids: impl IntoIterator<Item = u32>,
) -> Vec<ChoiceOption> {
    ids.into_iter()
        .map(|id| ChoiceOption {
            key: id.to_string(),
            text: destination_text(state, id),
            accessible_name: None,
        })
        .collect()
}

/// The card whose windows the list shows: the one the filter names, else the first the page
/// offers ([`initial_card`]).
pub(super) fn shown_card(state: &AreasState, cards: &[AreaCard]) -> Option<u32> {
    match state.filter() {
        AreaFilter::Area(card) => Some(card),
        AreaFilter::All => initial_card(cards),
    }
}

/// The windows of the card shown that pass the search, narrowed to the monitor `tab` names.
pub(super) fn listed(state: &AreasState, shown: Option<u32>, tab: Option<u32>) -> Vec<AreaWindow> {
    shown
        .map_or_else(Vec::new, |card| state.windows_on_card(card))
        .into_iter()
        .filter(|window| tab.is_none_or(|only| window.output == Some(only)))
        .collect()
}

/// The picture the miniature of `card` draws: the cells of the layout in
/// use, spaced and with the floating windows stacked over them as the `thumb` does
/// ([`thumbnail_cells_with`]): one piece per window it arranges that shows (the ones another
/// covers take no piece and count as [`Miniature::hidden`]), each with the letter of its window.
pub(super) fn miniature(
    state: &AreasState,
    model: &PreferencesModel,
    card: &AreaCard,
    tab: Option<u32>,
    picture_aspect: Option<f64>,
) -> Miniature {
    let drawn = &model.drawn;
    let options = LayoutOptions {
        main_pane_count: usize::try_from(model.main_pane_count).unwrap_or(usize::MAX),
        main_pane_ratio: main_pane_ratio_fraction(model.main_pane_ratio_percent),
        margins: Insets::default(),
    };
    let initials = state.card_initials(card.area, tab);
    let piece = |cell: &ThumbnailCell| MiniaturePiece {
        rect: cell.rect,
        letter: cell.letter.clone(),
        main: cell.kind == CellKind::Main,
    };
    let cells = thumbnail_cells_with(card.layout, &initials, &options, drawn);
    let (floating, tiled): (Vec<_>, Vec<_>) = cells
        .iter()
        .partition(|cell| cell.kind == CellKind::Floating);
    Miniature {
        layout: card.layout,
        tiled: tiled.into_iter().map(piece).collect(),
        floating: floating.into_iter().map(piece).collect(),
        hidden: thumbnail_hidden_with(card.layout, &initials, &options, drawn),
        picture_aspect,
    }
}

/// The picture frame of a card: the band every card of the board holds its picture in, 16:10 and
/// as wide as its card (`.lv`), whatever the shape of its monitor, so the name, the caption and
/// the pop-up of every card start at one height. The card's own least width
/// (`AreaCardMinWidth`) is what keeps the board's cards from narrowing.
pub(super) fn thumbnail_frame(card: &AreaCard, drawn: &DrawnValues) -> PreviewFrame {
    PreviewFrame {
        layout: Some(card.layout),
        aspect: drawn.areas.thumbnail_aspect,
        cap_width: None,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    }
}

/// How tall the picture of a monitor of `resolution` is for its width when that monitor is taller
/// than wide (`.lv.tallscreen`): the picture keeps that aspect inside its band. `None` for a
/// picture that fills the band.
pub(super) fn portrait_aspect(resolution: Option<(u32, u32)>, drawn: &DrawnValues) -> Option<f64> {
    resolution
        .is_some_and(|(width, height)| height > width)
        .then_some(drawn.areas.tall_aspect)
}

/// The caption of a card, one line (`small` under the name): the resolution of the monitor
/// when known, how many windows it holds, and how many of them float when any does.
pub(super) fn caption(resolution: Option<TextRef>, windows: usize, floating: usize) -> TextRef {
    let mut parts: Vec<TextRef> = resolution.into_iter().collect();
    parts.push(TextRef::new(tessera_i18n::ids::UI_AREAS_COUNT).arg("count", count(windows)));
    parts.extend(
        (floating > 0)
            .then(|| TextRef::new(areas_text::CARD_FLOATING).arg("count", count(floating))),
    );
    let mut parts = parts.into_iter();
    let first = parts.next().expect("a caption always names the windows");
    match (parts.next(), parts.next()) {
        (None, _) => first,
        (Some(second), None) => TextRef::new(tessera_i18n::ids::UI_AREAS_CARD_CAPTION_2)
            .arg("first", TextArg::Text(first))
            .arg("second", TextArg::Text(second)),
        (Some(second), Some(third)) => TextRef::new(tessera_i18n::ids::UI_AREAS_CARD_CAPTION_3)
            .arg("first", TextArg::Text(first))
            .arg("second", TextArg::Text(second))
            .arg("third", TextArg::Text(third)),
    }
}

pub(super) fn area_card(
    bindings: &mut Bindings,
    board: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    card: &AreaCard,
    shown: Option<u32>,
    tab: Option<u32>,
) -> TreeNode {
    let key = card.area.to_string();
    let id = cards::card_id(board, &key);
    let name = named_area(state, card.area, &card.name);
    let layout = TextRef::new(layout_message(card.layout));
    let label = TextRef::new(tessera_i18n::ids::UI_AREAS_CARD_LABEL)
        .arg("name", name.clone())
        .arg("tiled", count(card.tiled))
        .arg("floating", count(card.floating))
        .arg("layout", TextArg::Text(layout));
    let size = state
        .moves_to_monitors()
        .then(|| monitor_resolution(model, card.area))
        .flatten();
    let resolution = size.map(|(width, height)| {
        TextRef::new(areas_text::CARD_RESOLUTION)
            .arg("width", TextArg::Count(i64::from(width)))
            .arg("height", TextArg::Count(i64::from(height)))
    });
    let frame = thumbnail_frame(card, &model.drawn);
    let thumbnail = TreeNode::new(id.child("thumbnail"), NodeKind::Preview)
        .with_text(label.clone())
        // Every card's picture is as tall as the tallest one on the board.
        .with_layout(LayoutSpec {
            shared_extent: Some(SharedExtent::Height),
            ..LayoutSpec::of(NodeKind::Preview)
        })
        .with_preview(frame)
        .with_miniature(miniature(
            state,
            model,
            card,
            tab,
            portrait_aspect(size, &model.drawn),
        ));
    // The name takes what the mark of the card the user is on leaves, on one line; the mark makes
    // no card's line taller than the others', so what stands under it starts at one height.
    let head_id = id.child("head");
    let here = card.here.then(|| {
        TreeNode::new(head_id.child("here"), NodeKind::Info)
            .with_text(TextRef::new(areas_text::HERE))
            .with_look(Look::Here)
    });
    let head = TreeNode::new(head_id, NodeKind::Group)
        .with_text(match &name {
            TextArg::Text(text) => text.clone(),
            TextArg::Data(name) => TextRef::verbatim(name),
            TextArg::Count(_) | TextArg::Shortcut(_) | TextArg::Lines(_) => {
                unreachable!("a name is text or data")
            }
        })
        .with_heading(HeadingLevel::Two)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            // The name under the picture.
            lead: Some(Spacing::Related),
            // `.area-pick .nm { font-weight: 650 }`.
            weight: Weight::Heading,
            trail: true,
            lines: Some(NonZeroU8::MIN),
            shared_extent: Some(SharedExtent::Height),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(here);
    // The caption hangs under the name as the `small` under `.nm`, which leaves
    // no space between them.
    // One line, cut at its tail; the whole caption is its accessible name.
    let caption_text = caption(resolution, card.tiled + card.floating, card.floating);
    let caption = TreeNode::new(id.child("caption"), NodeKind::Note)
        .with_text(caption_text.clone())
        .with_accessible_name(caption_text)
        .with_layout(LayoutSpec {
            lines: Some(NonZeroU8::MIN),
            ..LayoutSpec::of(NodeKind::Note)
        });
    let offered = layout_options(model.layouts.cycle(), card.layout);
    let layout_choice = bindings
        .control(
            id.child("layout"),
            NodeKind::Choice,
            Message::Layout(card.area),
        )
        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_LAYOUT_IN_USE_FOR).arg("area", name))
        .with_layout(LayoutSpec {
            // The card's own gap (`gap: None` below) leaves the related gap the select stands
            // under the caption with.
            lead: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Choice)
        })
        .with_options(
            offered.iter().map(|layout| ChoiceOption {
                key: layout_entry(*layout).action.to_owned(),
                text: TextRef::new(layout_message(*layout)),
                accessible_name: None,
            }),
            offered.iter().position(|layout| *layout == card.layout),
        );
    bindings
        .control(id, NodeKind::Card, Message::Show(card.area))
        .with_text(label)
        .with_look(Look::AreaCard)
        .with_state(NodeState::Checked(shown == Some(card.area)))
        // The board wraps: a card is never narrower than the board gives one. The parts of the
        // card set their own lead: the caption takes none.
        .with_layout(LayoutSpec {
            size: SizeRule::AtLeast(Measure::AreaCardMinWidth),
            pad: Some(Spacing::PanelInset),
            gap: None,
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(thumbnail)
        .with_child(head)
        .with_child(caption)
        .with_child(layout_choice)
}
