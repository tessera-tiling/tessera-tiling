// SPDX-License-Identifier: GPL-3.0-or-later
//! Painting the diagrams: spacing highlight, monitor topology and mouse.

use super::*;

/// Paints an accent callout band over the active [`SpacingHighlight`] region in `plan`.
pub fn paint_spacing_highlight(
    painter: &mut dyn VectorPainter,
    plan: &PicturePlan,
    highlight: SpacingHighlight,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
) {
    let Some(screen) = &plan.screen else {
        return;
    };
    let frame = screen.frame.rect;
    let accent = Rgba::from_hud(theme.color(Color::Accent, scheme)).with_alpha_factor(0.35);
    let band = (frame.width.min(frame.height) * 0.08).max(4.0);
    let top_inset = screen
        .strip
        .map_or(0.0, |strip| strip.shape.rect.y + strip.shape.rect.height);

    let rects: Vec<RectF> = match highlight {
        SpacingHighlight::Gap => vec![RectF {
            x: frame.x + (frame.width - band) / 2.0,
            y: frame.y + top_inset + band,
            width: band,
            height: (frame.height - top_inset - 2.0 * band).max(band),
        }],
        SpacingHighlight::MarginTop => vec![RectF {
            x: frame.x,
            y: frame.y + top_inset,
            width: frame.width,
            height: band,
        }],
        SpacingHighlight::MarginBottom => vec![RectF {
            x: frame.x,
            y: frame.y + frame.height - band,
            width: frame.width,
            height: band,
        }],
        SpacingHighlight::MarginLeft => vec![RectF {
            x: frame.x,
            y: frame.y + top_inset,
            width: band,
            height: (frame.height - top_inset).max(band),
        }],
        SpacingHighlight::MarginRight => vec![RectF {
            x: frame.x + frame.width - band,
            y: frame.y + top_inset,
            width: band,
            height: (frame.height - top_inset).max(band),
        }],
        SpacingHighlight::MarginAll => vec![
            RectF {
                x: frame.x,
                y: frame.y + top_inset,
                width: frame.width,
                height: band,
            },
            RectF {
                x: frame.x,
                y: frame.y + frame.height - band,
                width: frame.width,
                height: band,
            },
            RectF {
                x: frame.x,
                y: frame.y + top_inset,
                width: band,
                height: (frame.height - top_inset).max(band),
            },
            RectF {
                x: frame.x + frame.width - band,
                y: frame.y + top_inset,
                width: band,
                height: (frame.height - top_inset).max(band),
            },
        ],
    };

    for rect in rects {
        painter.fill_rounded_rect(rect, band / 2.0, accent);
    }
}

/// Paints [`paint_spacing_preview`] followed by [`paint_spacing_highlight`] when `highlight` is set.
pub fn paint_spacing_preview_with_highlight(
    painter: &mut dyn VectorPainter,
    plan: &PicturePlan,
    palette: &PreviewPalette,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
    highlight: Option<SpacingHighlight>,
) {
    paint_spacing_preview(painter, plan, palette, theme, scheme);
    if let Some(highlight) = highlight {
        paint_spacing_highlight(painter, plan, highlight, theme, scheme);
    }
}

/// Paints a proportional [`MonitorTopology`] diagram inside `width` x `height`.
pub fn paint_monitor_topology(
    painter: &mut dyn VectorPainter,
    topology: &MonitorTopology,
    width: f64,
    height: f64,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
) {
    let rects = topology.fit_rects(width, height);
    if rects.is_empty() {
        return;
    }
    let accent = Rgba::from_hud(theme.color(Color::Accent, scheme));
    let card = Rgba::from_hud(theme.color(Color::Card, scheme));
    let separator = Rgba::from_hud(theme.color(Color::Separator, scheme));
    let text = Rgba::from_hud(theme.color(Color::Text, scheme));

    for (mon, mut rect) in rects {
        if rect.height > rect.width {
            let min_w = topology.min_node_width().min(width);
            if rect.width < min_w {
                let delta = min_w - rect.width;
                rect.x = (rect.x - delta * 0.5).max(0.0);
                rect.width = min_w;
            }
        }
        let radius = (rect.width.min(rect.height) * 0.08).clamp(3.0, 8.0);
        if mon.active {
            painter.fill_rounded_rect(rect, radius, accent.with_alpha_factor(0.14));
            painter.stroke_rounded_rect(rect, radius, accent, 2.0, None);
        } else {
            painter.fill_rounded_rect(rect, radius, card);
            painter.stroke_rounded_rect(rect, radius, separator, 1.0, None);
        }
        let label_size = (rect.height * 0.24).clamp(9.0, 13.0);
        let ink = if mon.active { accent } else { text };
        painter.draw_centered_text(
            rect,
            &mon.name,
            label_size,
            if mon.active {
                Weight::Semibold
            } else {
                Weight::Regular
            },
            ink,
        );
    }
}

/// Paints a mouse option [`DiagramGeometry`] centered and scaled into `width` x `height`, every
/// stroke in `stroke` (the `.diagram` colour of the prototype).
pub fn paint_mouse_diagram(
    painter: &mut dyn VectorPainter,
    diagram: &DiagramGeometry,
    width: f64,
    height: f64,
    stroke: PreviewColor,
) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let fit = DiagramFit::of(width, height);
    let accent = Rgba::from_preview(stroke, 1.0);
    let stroke_width = fit.length(diagram.stroke);
    let dash = (fit.length(diagram.dash), fit.length(diagram.dash));
    let radius = fit.length(diagram.frame_radius);
    let round_caps = diagram.line_ends == LineEnds::Round;
    let frame_count = diagram
        .shapes
        .iter()
        .filter(|shape| matches!(shape, Shape::Frame { .. }))
        .count();
    let mut frame_index = 0usize;

    for shape in diagram.shapes {
        match shape {
            Shape::Frame { x, y, w, h, dashed } => {
                let (left, top) = fit.point(*x, *y);
                let rect = RectF {
                    x: left,
                    y: top,
                    width: fit.length(f64::from(*w)),
                    height: fit.length(f64::from(*h)),
                };
                // When two frames are shown, the second frame is the target/drop zone.
                let is_target_zone = frame_count > 1 && frame_index == 1 && !*dashed;
                frame_index += 1;
                if is_target_zone {
                    painter.fill_rounded_rect(rect, radius, accent.with_alpha_factor(0.14));
                    painter.stroke_rounded_rect(rect, radius, accent, stroke_width, None);
                } else {
                    painter.stroke_rounded_rect(
                        rect,
                        radius,
                        accent,
                        stroke_width,
                        if *dashed { Some(dash) } else { None },
                    );
                }
            }
            Shape::Line(pts) => {
                let mapped: Vec<PointF> = pts
                    .iter()
                    .map(|(px, py)| {
                        let (x, y) = fit.point(*px, *py);
                        PointF { x, y }
                    })
                    .collect();
                painter.stroke_polyline(&mapped, accent, stroke_width, round_caps);
                // Highlight vertical resize divider with a small accent handle pill at its midpoint.
                if pts.len() == 2 && pts[0].0 == pts[1].0 && (pts[0].1 - pts[1].1).abs() >= 20 {
                    let mid_x = (mapped[0].x + mapped[1].x) / 2.0;
                    let mid_y = (mapped[0].y + mapped[1].y) / 2.0;
                    let handle_w = fit.length(3.0);
                    let handle_h = fit.length(8.0);
                    painter.fill_rounded_rect(
                        RectF {
                            x: mid_x - handle_w / 2.0,
                            y: mid_y - handle_h / 2.0,
                            width: handle_w,
                            height: handle_h,
                        },
                        handle_w / 2.0,
                        accent,
                    );
                }
            }
            Shape::Closed(pts) => {
                let mapped: Vec<PointF> = pts
                    .iter()
                    .map(|(px, py)| {
                        let (x, y) = fit.point(*px, *py);
                        PointF { x, y }
                    })
                    .collect();
                painter.fill_polygon(&mapped, accent);
            }
        }
    }
}
