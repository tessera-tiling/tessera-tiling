// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture a library draws: how a scene, a spacing or a frame of the spacing turns into a
//! ready [`PicturePlan`].

use super::plan::{
    Badge, Canvas, PaletteRole, PictureClock, PictureFit, PicturePlan, ScreenGradient, ScreenPlan,
    Strip, TitleLine, WindowPlan, inset, keep_apart, round,
};
use super::{
    PreviewRect, PreviewScene, TILE_GAP_FLOOR_PX, screen_picture, spacing_windows, visible_windows,
    window_pose,
};
use crate::toolkit::component::{PreviewFrame, PreviewSpacing};
use crate::toolkit::drawn::{DrawnValues, WindowStyleValues};

/// The size of the picture of `frame` in logical pixels: a picture of the spacing is as wide as
/// the frame's cap (the screen without one), any other the width of its area narrowed by the cap;
/// the height is that width times the frame's aspect.
#[must_use]
pub fn extent(frame: &PreviewFrame, drawn: &DrawnValues) -> (f64, f64) {
    let width = if frame.spacing.is_some() {
        frame
            .cap_width
            .unwrap_or_else(|| f64::from(drawn.screen.width))
    } else {
        let area = f64::from(drawn.preview.area.width());
        frame.cap_width.map_or(area, |cap| area.min(cap))
    };
    (width, width * frame.aspect)
}

pub(super) fn scene_size(drawn: &DrawnValues) -> (f64, f64) {
    let area = drawn.preview.area;
    (f64::from(area.width()), f64::from(area.height()))
}

pub(super) fn canvas(drawn: &DrawnValues, fit: PictureFit) -> Canvas {
    let (width, height) = scene_size(drawn);
    let shape = PreviewRect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    Canvas {
        shape: round(shape, drawn.picture.canvas_radius * fit.unit()),
        fill: PaletteRole::Ink,
        opacity: drawn.picture.canvas_ink,
    }
}

#[allow(clippy::too_many_arguments)] // window parts are distinct; struct would only rename them
fn window(
    rect: PreviewRect,
    opacity: f64,
    accent: bool,
    layout: tessera_core::layout::LayoutId,
    style: WindowStyleValues,
    unit: f64,
    drawn: &DrawnValues,
) -> WindowPlan {
    let floating = layout == tessera_core::layout::LayoutId::Floating;
    let (fill, stroke, dots_role) = if floating {
        (
            PaletteRole::WindowFill,
            PaletteRole::WindowStroke,
            PaletteRole::WindowDots,
        )
    } else if accent {
        (
            PaletteRole::AccentFill,
            PaletteRole::AccentStroke,
            PaletteRole::AccentDots,
        )
    } else {
        (
            PaletteRole::WindowFill,
            PaletteRole::WindowStroke,
            PaletteRole::WindowDots,
        )
    };
    let (radius, border) = (style.radius * unit, style.border * unit);
    let picture = &drawn.picture;
    let title_line = (!floating && style.title_line && rect.fits_title_bar_at_scale(drawn, unit))
        .then_some(TitleLine {
            rect: PreviewRect {
                x: rect.x + border,
                y: rect.y + (style.border + picture.title_top - picture.title_thickness) * unit,
                width: rect.width - 2.0 * border,
                height: picture.title_thickness * unit,
            },
            role: dots_role,
            opacity: opacity * drawn.preview.title_bar.line_opacity,
        });
    WindowPlan {
        body: round(rect, radius),
        fill,
        opacity,
        outline: round(inset(rect, border / 2.0), radius - border / 2.0),
        outline_width: border,
        stroke,
        dash: floating.then_some((drawn.thumbnail.dash.0 * unit, drawn.thumbnail.dash.1 * unit)),
        title_line,
    }
}

pub(super) fn badge(hidden: usize, unit: f64, drawn: &DrawnValues) -> Option<Badge> {
    let badge = &drawn.picture.badge;
    let scene = scene_size(drawn);
    (hidden > 0).then(|| Badge {
        label: format!("+{hidden}"),
        text_size: badge.text * unit,
        weight: badge.weight,
        padding: badge.padding * unit,
        height: badge.height * unit,
        radius: badge.radius * unit,
        right: badge.right * unit,
        bottom: badge.bottom * unit,
        corner: (scene.0 - badge.right * unit, scene.1 - badge.bottom * unit),
        fill: PaletteRole::Canvas,
        ink: PaletteRole::WindowStroke,
    })
}

/// The picture of `scene` at `time_ms` in a `width` × `height` rectangle: the canvas, the
/// windows in their poses (each one that has arrived), and the badge for the windows the
/// finished arrangement hides. A rectangle under `drawn.picture.big_from` wide takes the small
/// look. `None` when the rectangle is empty.
#[must_use]
pub fn scene_plan(
    scene: &PreviewScene,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
    time_ms: u32,
) -> Option<PicturePlan> {
    let fit = PictureFit::of(width, height, drawn)?;
    let unit = fit.unit();
    let style = if width >= drawn.picture.big_from {
        drawn.picture.big
    } else {
        drawn.picture.small
    };
    let posed: Vec<_> = scene
        .windows
        .iter()
        .filter_map(|member| Some((member, window_pose(scene, time_ms, member.index)?)))
        .collect();
    let rects: Vec<PreviewRect> = posed.iter().map(|(_, pose)| pose.rect).collect();
    let (scene_width, scene_height) = scene_size(drawn);
    let rects = keep_apart(&rects, scene_width, scene_height, TILE_GAP_FLOOR_PX * unit);
    let windows: Vec<WindowPlan> = posed
        .iter()
        .zip(rects)
        .map(|((member, pose), rect)| {
            window(
                rect,
                pose.opacity,
                member.accent,
                scene.layout,
                style,
                unit,
                drawn,
            )
        })
        .collect();
    let badge = if windows.is_empty() {
        None
    } else {
        badge(scene.hidden_windows(), unit, drawn)
    };
    Some(PicturePlan {
        fit,
        canvas: Some(canvas(drawn, fit)),
        windows,
        cells: Vec::new(),
        badge,
        scene_size: scene_size(drawn),
        clock: Some(PictureClock::of(scene)),
        screen: None,
    })
}

/// The picture of `scene` after every window has arrived and settled: what a picture that does
/// not animate shows. `None` when the rectangle is empty.
#[must_use]
pub fn scene_plan_settled(
    scene: &PreviewScene,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
) -> Option<PicturePlan> {
    scene_plan(scene, drawn, width, height, scene.settled_ms())
}

/// The frame of the spacing in a `width` × `height` rectangle: the ring, the gradient and, when
/// the menu bar keeps its strip, the panel strip. The caller has checked that the frame leaves
/// room for the picture.
fn screen_plan(menu_bar: bool, drawn: &DrawnValues, width: f64, height: f64) -> ScreenPlan {
    let screen = &drawn.screen;
    let ring = screen.ring_stroke;
    let frame = PreviewRect {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    let strip_width = width - 2.0 * screen.padding;
    ScreenPlan {
        frame: round(inset(frame, ring / 2.0), screen.radius),
        ring_width: ring,
        ring_opacity: screen.ring_ink,
        gradient: ScreenGradient {
            start_opacity: screen.gradient_start,
            end_opacity: screen.gradient_end,
            end: PaletteRole::AccentFill,
        },
        strip: (menu_bar && strip_width > 0.0).then(|| Strip {
            shape: round(
                PreviewRect {
                    x: screen.padding,
                    y: screen.padding,
                    width: strip_width,
                    height: screen.bar,
                },
                screen.bar_radius,
            ),
            opacity: screen.bar_ink,
        }),
    }
}

/// The picture of the spacing in a `width` × `height` frame: the windows of the layout in use
/// with the main pane and the distances `spacing` declares, in the big look, with no canvas
/// behind them (the frame is the screen). The fit leaves the room the menu bar strip takes.
/// `None` when the frame leaves no room or the layout refuses the request.
#[must_use]
pub fn spacing_plan(
    spacing: &PreviewSpacing,
    drawn: &DrawnValues,
    width: f64,
    height: f64,
) -> Option<PicturePlan> {
    let (left, top, scale) = screen_picture(width, height, spacing.menu_bar, drawn)?;
    let fit = PictureFit { left, top, scale };
    let spaced = spacing_windows(
        spacing.layout,
        drawn.preview.spacing_windows,
        &spacing.layout_options(),
        spacing.style(),
    )?;
    let shown = visible_windows(&spaced);
    let windows = shown
        .iter()
        .map(|&index| {
            let member = spaced[index];
            window(
                member.rect,
                1.0,
                member.accent,
                spacing.layout,
                drawn.picture.big,
                fit.unit(),
                drawn,
            )
        })
        .collect();
    Some(PicturePlan {
        fit,
        canvas: None,
        windows,
        cells: Vec::new(),
        badge: badge(spaced.len() - shown.len(), fit.unit(), drawn),
        scene_size: scene_size(drawn),
        clock: None,
        screen: Some(screen_plan(spacing.menu_bar, drawn, width, height)),
    })
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_line_uses_the_drawn_bar_clearance_at_scale() {
        let mut drawn = DrawnValues::DEFAULT;
        drawn.preview.title_bar.line_y = 100.0;
        let plan = window(
            PreviewRect {
                x: 0.0,
                y: 0.0,
                width: 500.0,
                height: 30.0,
            },
            1.0,
            false,
            tessera_core::layout::LayoutId::Tall,
            drawn.picture.big,
            0.5,
            &drawn,
        );

        assert!(plan.title_line.is_none());
    }
}
