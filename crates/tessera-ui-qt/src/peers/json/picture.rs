// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of a node as JSON: monitor topology, miniatures, pieces, anchors and the picture plan of a preview.

use super::*;

/// The monitor topology of `node` as QML reads it: `null` for a node the core gives none.
pub fn monitor_topology_json(node: &TreeNode) -> serde_json::Value {
    use serde_json::json;

    node.monitor_topology
        .as_ref()
        .map_or(serde_json::Value::Null, |selector| {
            let topology = selector.topology();
            let width = selector.min_node_width() * topology.monitors.len().max(1) as f64;
            let aspect = topology.aspect();
            let height = width * aspect;
            json!({
                "aspect": aspect,
                "minimumNodeWidth": selector.min_node_width(),
                "width": width,
                "height": height,
                "scope": selector.active_scope().map(|scope| json!({
                    "label": scope.scope_label(),
                    "monitor": scope.monitor_name,
                    "resolution": scope.resolution_label(),
                })),
                "monitors": topology.fit_rects(width, height).into_iter().map(|(monitor, rect)| {
                    let (node_width, node_height) = monitor.node_size();
                    json!({
                    "id": monitor.id,
                    "name": monitor.name,
                    "connector": monitor.connector_line(),
                    "nodeWidth": node_width,
                    "nodeHeight": node_height,
                    "active": monitor.active,
                    "focused": monitor.focused,
                    "rect": {
                        "x": rect.x,
                        "y": rect.y,
                        "width": rect.width,
                        "height": rect.height,
                    },
                    })
                }).collect::<Vec<_>>(),
            })
        })
}

/// Where an overlay sits over its owner window, as the node declares it: the name of the
/// anchor and, where the core gives one, its distance in logical pixels
/// ([`EdgeGap::distance`](tessera_ui::toolkit::layout::EdgeGap::distance)). The QML anchors
/// natively to it and decides no side, no centring and no distance of its own.
pub fn anchor_json(anchor: Anchor, drawn: &DrawnValues) -> serde_json::Value {
    match anchor {
        Anchor::Center => serde_json::json!({ "kind": "center" }),
        Anchor::TopCenter => serde_json::json!({ "kind": "topcenter" }),
        Anchor::BottomCenter(gap) => {
            serde_json::json!({ "kind": "bottomcenter", "gap": gap.distance(drawn) })
        }
    }
}

/// A miniature window piece as a JSON object.
pub fn piece_json(piece: &MiniaturePiece) -> serde_json::Value {
    serde_json::json!({
        "rect": {
            "x": piece.rect.x,
            "y": piece.rect.y,
            "width": piece.rect.width,
            "height": piece.rect.height,
        },
        "letter": piece.letter,
        "main": piece.main,
    })
}

/// What the miniature of a card draws: the layout, the pieces, and hidden window count.
pub fn miniature_json(miniature: &Miniature) -> serde_json::Value {
    serde_json::json!({
        "layout": miniature.layout.key(),
        "tiled": miniature.tiled.iter().map(piece_json).collect::<Vec<_>>(),
        "floating": miniature.floating.iter().map(piece_json).collect::<Vec<_>>(),
        "hidden": miniature.hidden,
    })
}

/// A rectangle with rounded corners as a JSON object.
pub fn round_rect_json(r: RoundRect) -> serde_json::Value {
    serde_json::json!({
        "x": r.rect.x,
        "y": r.rect.y,
        "width": r.rect.width,
        "height": r.rect.height,
        "radius": r.radius,
    })
}

/// The "+N" badge of a picture plan as a JSON object (`HiddenBadge.qml` draws it).
pub(crate) fn badge_json(b: &Badge) -> serde_json::Value {
    serde_json::json!({
        "label": b.label,
        "textSize": b.text_size,
        "padding": b.padding,
        "height": b.height,
        "radius": b.radius,
        "right": b.right,
        "bottom": b.bottom,
        "corner": [b.corner.0, b.corner.1],
        "fill": format!("{:?}", b.fill).to_lowercase(),
        "ink": format!("{:?}", b.ink).to_lowercase(),
    })
}

/// A settled preview plan as a JSON object that QML preview delegates can draw from.
pub fn picture_plan_json(plan: &PicturePlan) -> serde_json::Value {
    serde_json::json!({
        "fit": {
            "left": plan.fit.left,
            "top": plan.fit.top,
            "scale": plan.fit.scale,
        },
        "canvas": plan.canvas.map(|c| serde_json::json!({
            "shape": round_rect_json(c.shape),
            "fill": format!("{:?}", c.fill).to_lowercase(),
            "opacity": c.opacity,
        })),
        "windows": plan.windows.iter().map(|w| serde_json::json!({
            "body": round_rect_json(w.body),
            "fill": format!("{:?}", w.fill).to_lowercase(),
            "opacity": w.opacity,
            "outline": round_rect_json(w.outline),
            "outlineWidth": w.outline_width,
            "stroke": format!("{:?}", w.stroke).to_lowercase(),
            "titleLine": w.title_line.map(|tl| serde_json::json!({
                "rect": {
                    "x": tl.rect.x,
                    "y": tl.rect.y,
                    "width": tl.rect.width,
                    "height": tl.rect.height,
                },
                "role": format!("{:?}", tl.role).to_lowercase(),
                "opacity": tl.opacity,
            })),
        })).collect::<Vec<_>>(),
        "cells": plan.cells.iter().map(|cp| serde_json::json!({
            "body": round_rect_json(cp.body),
            "fill": format!("{:?}", cp.fill).to_lowercase(),
            "outline": round_rect_json(cp.outline),
            "outlineWidth": cp.outline_width,
            "stroke": format!("{:?}", cp.stroke).to_lowercase(),
            "dash": cp.dash.map(|(d, g)| serde_json::json!([d, g])),
            "shadow": cp.shadow.iter().map(|s| round_rect_json(*s)).collect::<Vec<_>>(),
            "shadowColor": cp.shadow_color.hex(),
            "shadowAlpha": cp.shadow_alpha,
            "letter": cp.letter,
            "letterSize": cp.letter_size,
            "ink": format!("{:?}", cp.ink).to_lowercase(),
        })).collect::<Vec<_>>(),
        "badge": plan.badge.as_ref().map(badge_json),
        "sceneSize": [plan.scene_size.0, plan.scene_size.1],
        "clock": plan.clock.map(|c| serde_json::json!({
            "loopMs": c.loop_ms,
            "settledMs": c.settled_ms,
            "frameMs": c.frame_ms,
        })),
        "screen": plan.screen.map(|s| serde_json::json!({
            "frame": round_rect_json(s.frame),
            "ringWidth": s.ring_width,
            "ringOpacity": s.ring_opacity,
            "gradient": {
                "startOpacity": s.gradient.start_opacity,
                "endOpacity": s.gradient.end_opacity,
                "end": format!("{:?}", s.gradient.end).to_lowercase(),
            },
            "strip": s.strip.map(|st| serde_json::json!({
                "shape": round_rect_json(st.shape),
                "opacity": st.opacity,
            })),
        })),
    })
}
