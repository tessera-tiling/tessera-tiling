// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas page as JSON for QML: its nodes, miniatures, drawn values and scheme, and the choice a drop makes.

use crate::peers::factory::QtFactory;
use crate::peers::json::{badge_json, measure_name, monitor_topology_json, palette_json};
use serde_json::{Value, json};
use tessera_ui::preview::{
    AREA_PICTURE_CANVAS_OPACITY, AREA_PICTURE_GLYPH_WEIGHT, AREA_PICTURE_PASSES, HALF_CAPITAL,
    PreviewColor, area_picture_ink, area_picture_tone, thumbnail_plan,
};
use tessera_ui::toolkit::component::{
    Level, Look, Miniature, MiniaturePiece, NodeState, TagTone, TreeNode,
};
use tessera_ui::toolkit::drawn::{DrawnValues, SchemeValues};
use tessera_ui::toolkit::layout::{Compact, child_form, container_form};

pub(crate) fn node_json(factory: &QtFactory, node: &TreeNode) -> Option<Value> {
    let record = factory.record(&node.id)?;
    let id = node.id.to_string();
    let last = id.rsplit('/').next().unwrap_or_default();
    let (name, key) = match last.split_once(':') {
        Some((name, key)) => (name.to_owned(), Some(key.to_owned())),
        None => (last.to_owned(), None),
    };
    let container = container_form(&record.layout, node.look, false, &record.drawn);
    let child = child_form(&record.layout, false);
    let word = |value: &dyn std::fmt::Debug| format!("{value:?}").to_lowercase();
    Some(json!({
        "id": id,
        "name": name,
        "key": key,
        "kind": format!("{:?}", node.kind),
        "text": record.text,
        "accessibleName": record.accessible_name,
        "checked": match record.state {
            NodeState::Checked(on) => Some(on),
            _ => None,
        },
        "value": match &record.state {
            NodeState::Text(text) => Some(text.clone()),
            _ => None,
        },
        "options": record
            .options
            .iter()
            .map(|option| json!({ "key": option.key, "text": option.text }))
            .collect::<Vec<_>>(),
        "selected": record.selected,
        "enabled": record.enabled,
        "failure": record.level == Level::Failure,
        "axis": word(&container.axis),
        "align": word(&container.align),
        "gap": container.gap.map(|gap| word(&gap)),
        // The weight of the node's text, as the CSS number the core declares (`Weight::css`).
        "weight": child.weight.css(),
        "stack": child.compact == Compact::Stack,
        // The named space before this child, in place of the container gap: the QML puts it above the node.
        "lead": child.lead.map(|lead| word(&lead)),
        // The measure the node names for its extent (a card's least width): `Ui.measure` maps it.
        "size": measure_name(child.size),
        "brand": matches!(node.look, Look::Tag(TagTone::Brand)),
        "marksStart": node.window_marks_start(),
        // The symbol beside the text, by name: the QML maps it to its own glyph (`Ui.symbol`).
        "symbol": node.symbol.map(|symbol| word(&symbol)),
        "symbolArt": record.symbol_art,
        "miniature": node
            .miniature
            .as_ref()
            .map(|miniature| miniature_json(miniature, &record.drawn)),
        "children": node
            .children
            .iter()
            .filter_map(|child| node_json(factory, child))
            .collect::<Vec<_>>(),
        "monitorTopology": monitor_topology_json(node),
    }))
}

/// What the picture of a card draws. `badge` counts the windows the layout covers, `null` for
/// none; its measures are pixels, whatever the width of the card.
pub(crate) fn miniature_json(miniature: &Miniature, drawn: &DrawnValues) -> Value {
    let pieces = |pieces: &[MiniaturePiece]| {
        pieces
            .iter()
            .map(|piece| {
                json!({
                    "rect": [piece.rect.x, piece.rect.y, piece.rect.width, piece.rect.height],
                    "letter": piece.letter,
                    "main": piece.main,
                    "tone": area_picture_tone(piece.main),
                })
            })
            .collect::<Vec<_>>()
    };
    let area = drawn.preview.area;
    let badge = thumbnail_plan(
        &[],
        miniature.hidden,
        drawn,
        f64::from(area.width()),
        f64::from(area.height()),
        None,
    )
    .and_then(|plan| plan.badge);
    json!({
        "tiled": pieces(&miniature.tiled),
        "floating": pieces(&miniature.floating),
        "badge": badge.as_ref().map(badge_json),
        // Height over width of a picture narrower than its area, `null` for one that fills it.
        "pictureAspect": miniature.picture_aspect,
    })
}

pub(crate) fn drawn_json(drawn: &DrawnValues) -> Value {
    let card = drawn.card;
    let chip = drawn.chip;
    json!({
        "card": {
            "radius": card.radius,
            "borderWidth": card.border_width,
            "paddingBlock": card.padding_block,
            "paddingInline": card.padding_inline,
            "innerMargin": card.margin,
        },
        "chip": {
            "radius": chip.radius,
            "borderWidth": chip.border_width,
            "paddingBlock": chip.padding_block,
            "paddingInline": chip.padding_inline,
        },
        "windowRow": { "minHeight": drawn.areas.row_min_height },
        "tagRadius": drawn.areas.tag.radius,
        "hereRadius": drawn.areas.here.radius,
        "areas": {
            "cardPadding": drawn.areas.card_padding,
            "cardGap": drawn.areas.card_gap,
            "selectedBorderWidth": drawn.areas.selected_border_width,
            "thumbnailAspect": drawn.areas.thumbnail_aspect,
            "filterWidth": drawn.areas.filter_width,
        },
        "area": [drawn.preview.area.width(), drawn.preview.area.height()],
        "stroke": drawn.preview.window_stroke,
        "canvasPadding": drawn.preview.canvas_padding,
        "canvasRadius": drawn.preview.canvas_radius,
        "windowRadius": drawn.preview.window_radius,
        "dash": [drawn.thumbnail.dash.0, drawn.thumbnail.dash.1],
        "shadowLayers": drawn.thumbnail.shadow_layers,
        "shadowOffset": drawn.thumbnail.shadow_offset,
        "shadowGrowth": drawn.thumbnail.shadow_growth,
        "shadowAlpha": drawn.thumbnail.shadow_alpha,
        "shadowColor": drawn.thumbnail.shadow_color.hex(),
        "paintPasses": AREA_PICTURE_PASSES,
        "canvasOpacity": AREA_PICTURE_CANVAS_OPACITY,
        "glyphWeight": AREA_PICTURE_GLYPH_WEIGHT.css(),
        "glyphBaseline": HALF_CAPITAL,
        "light": scheme_json(&drawn.light),
        "dark": scheme_json(&drawn.dark),
    })
}

pub(crate) fn scheme_json(scheme: &SchemeValues) -> Value {
    let colors = |fill: PreviewColor, stroke: PreviewColor, dots: PreviewColor| json!({ "fill": fill.hex(), "stroke": stroke.hex(), "dots": dots.hex() });
    let (window, accent) = (scheme.preview.window, scheme.preview.accent);
    let ink = area_picture_ink(&scheme.preview);
    json!({
        "window": colors(window.fill, window.stroke, window.dots),
        "accent": colors(accent.fill, accent.stroke, accent.dots),
        "miniature": {
            "tiled": { "fill": ink.tile.hex(), "letter": ink.tiled_letter.hex() },
            "main": { "fill": ink.main.hex(), "letter": ink.main_letter.hex() },
            "outline": ink.outline_and_floating_letter.hex(),
        },
        "palette": palette_json(&scheme.preview),
    })
}
