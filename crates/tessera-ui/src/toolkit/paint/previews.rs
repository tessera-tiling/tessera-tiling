// SPDX-License-Identifier: GPL-3.0-or-later
//! Painting the previews: window plans, badges, cells, screens, layouts, areas, spacing, HUD and menu.

use super::*;

pub(super) fn paint_window_plan(
    painter: &mut dyn VectorPainter,
    window: &WindowPlan,
    palette: &PreviewPalette,
) {
    let fill = Rgba::from_preview(palette.color(window.fill), window.opacity);
    painter.fill_rounded_rect(window.body.rect.into(), window.body.radius, fill);

    let stroke = Rgba::from_preview(palette.color(window.stroke), window.opacity);
    painter.stroke_rounded_rect(
        window.outline.rect.into(),
        window.outline.radius,
        stroke,
        window.outline_width,
        window.dash,
    );

    if let Some(title) = window.title_line {
        let title_color = Rgba::from_preview(palette.color(title.role), title.opacity);
        painter.fill_rounded_rect(title.rect.into(), 0.0, title_color);
    }
}

pub(super) fn paint_badge(
    painter: &mut dyn VectorPainter,
    badge: &Badge,
    palette: &PreviewPalette,
) {
    let width = badge.width();
    let rect = RectF {
        x: badge.corner.0 - width,
        y: badge.corner.1 - badge.height,
        width,
        height: badge.height,
    };
    let fill = Rgba::from_preview(palette.color(badge.fill), 1.0);
    let ink = Rgba::from_preview(palette.color(badge.ink), 1.0);
    painter.fill_rounded_rect(rect, badge.radius, fill);
    painter.draw_centered_text(rect, &badge.label, badge.text_size, badge.weight, ink);
}

pub(super) fn paint_cell_plan(
    painter: &mut dyn VectorPainter,
    cell: &CellPlan,
    palette: &PreviewPalette,
) {
    for shadow in &cell.shadow {
        let shadow_color = Rgba::from_preview(cell.shadow_color, cell.shadow_alpha);
        painter.fill_rounded_rect(shadow.rect.into(), shadow.radius, shadow_color);
    }
    let fill = Rgba::from_preview(palette.color(cell.fill), 1.0);
    painter.fill_rounded_rect(cell.body.rect.into(), cell.body.radius, fill);

    let stroke = Rgba::from_preview(palette.color(cell.stroke), 1.0);
    painter.stroke_rounded_rect(
        cell.outline.rect.into(),
        cell.outline.radius,
        stroke,
        cell.outline_width,
        cell.dash,
    );

    let ink = Rgba::from_preview(palette.color(cell.ink), 1.0);
    painter.draw_centered_text(
        cell.body.rect.into(),
        &cell.letter,
        cell.letter_size,
        cell.letter_weight,
        ink,
    );
}

pub(super) fn paint_screen_frame(
    painter: &mut dyn VectorPainter,
    screen: &ScreenPlan,
    palette: &PreviewPalette,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
) {
    let ink = Rgba::from_hud(theme.color(Color::Text, scheme));
    let start = Rgba::from_hud(theme.color(Color::Accent, scheme))
        .with_alpha_factor(screen.gradient.start_opacity);
    let end = Rgba::from_preview(
        palette.color(screen.gradient.end),
        screen.gradient.end_opacity,
    );
    painter.fill_rounded_rect_gradient(screen.frame.rect.into(), screen.frame.radius, start, end);
    painter.stroke_rounded_rect(
        screen.frame.rect.into(),
        screen.frame.radius,
        ink.with_alpha_factor(screen.ring_opacity),
        screen.ring_width,
        None,
    );
    if let Some(strip) = screen.strip {
        painter.fill_rounded_rect(
            strip.shape.rect.into(),
            strip.shape.radius,
            ink.with_alpha_factor(strip.opacity),
        );
    }
}

/// Paints the plan's monitor canvas, the first step of every picture that carries one.
fn paint_canvas(painter: &mut dyn VectorPainter, plan: &PicturePlan, palette: &PreviewPalette) {
    if let Some(canvas) = plan.canvas {
        let color = Rgba::from_preview(palette.color(canvas.fill), canvas.opacity);
        painter.fill_rounded_rect(canvas.shape.rect.into(), canvas.shape.radius, color);
    }
}

/// Paints a [`PicturePlan`] for a layout preview using `painter` and `palette`.
pub fn paint_layout_preview(
    painter: &mut dyn VectorPainter,
    plan: &PicturePlan,
    palette: &PreviewPalette,
) {
    painter.save();
    painter.translate(plan.fit.left, plan.fit.top);
    painter.scale(plan.fit.scale, plan.fit.scale);

    paint_canvas(painter, plan, palette);

    for window in &plan.windows {
        paint_window_plan(painter, window, palette);
    }

    if let Some(badge) = &plan.badge {
        paint_badge(painter, badge, palette);
    }

    painter.restore();
}

/// Paints a [`PicturePlan`] for a layout area miniature using `painter` and `palette`.
pub fn paint_area_miniature(
    painter: &mut dyn VectorPainter,
    plan: &PicturePlan,
    palette: &PreviewPalette,
) {
    painter.save();
    painter.translate(plan.fit.left, plan.fit.top);
    painter.scale(plan.fit.scale, plan.fit.scale);

    paint_canvas(painter, plan, palette);

    for cell in &plan.cells {
        paint_cell_plan(painter, cell, palette);
    }

    if let Some(badge) = &plan.badge {
        paint_badge(painter, badge, palette);
    }

    painter.restore();
}

/// Paints a [`PicturePlan`] for the spacing preview (screen frame + windows) using `painter`.
pub fn paint_spacing_preview(
    painter: &mut dyn VectorPainter,
    plan: &PicturePlan,
    palette: &PreviewPalette,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
) {
    if let Some(screen) = &plan.screen {
        paint_screen_frame(painter, screen, palette, theme, scheme);
    }
    paint_layout_preview(painter, plan, palette);
}

/// Paints the [`HudCard`] background and optional border inside `bounds`.
pub fn paint_hud_card(
    painter: &mut dyn VectorPainter,
    card: &HudCard,
    bounds: RectF,
    theme: &dyn ThemePalette,
    scheme: ColorScheme,
) {
    let background = Rgba::from_hud(card.background.resolve_with(theme, scheme));
    painter.fill_rounded_rect(bounds, f64::from(card.radius), background);

    if card.border_width > 0 {
        let border = Rgba::from_hud(card.text.resolve_with(theme, scheme));
        painter.stroke_rounded_rect(
            bounds,
            f64::from(card.radius),
            border,
            f64::from(card.border_width),
            None,
        );
    }
}

/// Paints the sign of a warning or a failure in the square `place`: a filled triangle or a filled
/// circle, each with an exclamation mark in the colour of the card, so the colour is not the only
/// cue. Any other level has no sign. `resolve` gives the value a role of the card has now.
pub fn paint_level_sign(
    painter: &mut dyn VectorPainter,
    card: &HudCard,
    level: Level,
    place: RectF,
    resolve: &dyn Fn(ColorSpec) -> HudColor,
) {
    // The artwork is on a grid of 24 units.
    let unit = place.width / 24.0;
    let at = |x: f64, y: f64| PointF {
        x: place.x + x * unit,
        y: place.y + y * unit,
    };
    let disc = |x: f64, y: f64, radius: f64| RectF {
        x: place.x + (x - radius) * unit,
        y: place.y + (y - radius) * unit,
        width: 2.0 * radius * unit,
        height: 2.0 * radius * unit,
    };
    let (top, bottom, dot) = match level {
        Level::Warning => {
            let color = Rgba::from_hud(resolve(card.warning));
            let edge = [
                at(12.0, 4.0),
                at(22.0, 21.0),
                at(2.0, 21.0),
                at(12.0, 4.0),
                at(22.0, 21.0),
            ];
            painter.fill_polygon(&edge[..3], color);
            painter.stroke_polyline(&edge, color, 3.0 * unit, true);
            (9.5, 14.0, 18.3)
        }
        Level::Failure => {
            let color = Rgba::from_hud(resolve(card.failure));
            painter.fill_rounded_rect(disc(12.0, 12.0, 11.0), 11.0 * unit, color);
            (6.5, 12.8, 17.2)
        }
        Level::Info | Level::Success => return,
    };
    let ink = Rgba::from_hud(resolve(card.background.alpha(100)));
    painter.stroke_polyline(&[at(12.0, top), at(12.0, bottom)], ink, 2.6 * unit, true);
    painter.fill_rounded_rect(disc(12.0, dot, 1.5), 1.5 * unit, ink);
}

/// Paints a menu layout thumbnail into `painter` using `drawn` tokens.
/// Returns `false` if `layout` has no valid arrangement frames.
pub fn paint_menu_thumbnail(
    painter: &mut dyn VectorPainter,
    layout: LayoutId,
    drawn: &DrawnValues,
) -> bool {
    let Some(frames) =
        arrangement_frames(layout, MENU_THUMBNAIL_WINDOWS, &LayoutOptions::default())
    else {
        return false;
    };
    let area = drawn.tray_thumbnail;
    let width = drawn.menu.thumbnail_width.round().max(1.0);
    let area_width = f64::from(area.width().max(1));
    let area_height = f64::from(area.height().max(1));
    let height = ((width * area_height + area_width / 2.0) / area_width)
        .floor()
        .max(1.0);
    let tile = Rgba::from_preview(drawn.dark.preview.canvas, f64::from(0x33) / 255.0);
    painter.fill_rounded_rect(
        RectF {
            x: 0.0,
            y: 0.0,
            width,
            height,
        },
        0.0,
        tile,
    );
    let brand = Rgba::from_preview(drawn.dark.preview.accent.fill, 1.0);
    let sx = width / area_width;
    let sy = height / area_height;
    for (index, frame) in frames.into_iter().enumerate() {
        let rect = RectF {
            x: frame.x * sx,
            y: frame.y * sy,
            width: (frame.width * sx - 1.0).max(1.0),
            height: (frame.height * sy - 1.0).max(1.0),
        };
        if index == 0 {
            painter.fill_rounded_rect(rect, 0.0, brand);
        } else {
            painter.stroke_rounded_rect(rect, 0.0, brand, 1.0, None);
        }
    }
    true
}
