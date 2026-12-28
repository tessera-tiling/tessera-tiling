// SPDX-License-Identifier: GPL-3.0-or-later
//! The core's pictures as SVG: a [`PicturePlan`] or a [`DiagramPlan`] painted through the same
//! [`VectorPainter`] the other platforms draw with, so the Windows preview reads the core's
//! geometry and palette and keeps no color of its own. The WinUI painter hands the text to an
//! `Image`; tests read the text without WinUI.

use std::fmt::Write as _;
use tessera_ui::preferences::diagram::{DiagramGeometry, LineEnds, Shape};
use tessera_ui::preferences::pages::previews::{DiagramPlan, diagram_plan, picture_plan_settled};
use tessera_ui::preview::{PicturePlan, PreviewPalette};
use tessera_ui::toolkit::component::PreviewFrame;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::toolkit::paint::{
    Rgba, paint_area_miniature, paint_layout_preview, paint_spacing_preview,
};
pub use tessera_ui_platform_windows::render::miniature_svg;
use tessera_ui_platform_windows::render::{SvgPainter, document, palette_of, stroke};

use super::WinUiThemePalette;

/// `plan` painted into a `width` × `height` rectangle, as the core draws it: the spacing
/// picture on its screen, an area miniature, or a layout.
pub fn plan_svg(
    plan: &PicturePlan,
    drawn: &DrawnValues,
    scheme: ColorScheme,
    width: f64,
    height: f64,
) -> String {
    let palette = palette_of(drawn, scheme);
    let mut painter = SvgPainter::default();
    if plan.screen.is_some() {
        paint_spacing_preview(&mut painter, plan, &palette, &WinUiThemePalette, scheme);
    } else if !plan.cells.is_empty() {
        paint_area_miniature(&mut painter, plan, &palette);
    } else {
        paint_layout_preview(&mut painter, plan, &palette);
    }
    document(width, height, painter.body())
}

/// The picture of `frame` in `width` × `height`, or `None` when the core draws nothing there.
pub fn preview_svg(
    frame: &PreviewFrame,
    drawn: &DrawnValues,
    scheme: ColorScheme,
    width: f64,
    height: f64,
) -> Option<String> {
    frame
        .artwork(
            drawn,
            scheme == ColorScheme::Dark,
            false,
            width,
            height,
            tessera_ui::preview::artwork::Playback::Still,
        )
        .map(|artwork| artwork.into_svg())
}

pub fn artwork_png(
    artwork: &tessera_ui::preview::artwork::Frame,
    width: f64,
    height: f64,
) -> Option<Vec<u8>> {
    let pixels = artwork.raster((width * 2.0).round() as u32, (height * 2.0).round() as u32)?;
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, pixels.width as u32, pixels.height as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&pixels.rgba)
        .ok()?;
    Some(bytes)
}

/// The label of the "+N" badge of a picture, in the pixels of its rectangle. `SvgImageSource`
/// draws no `<text>`: the pill comes in the SVG and the caller lays this label over it.
pub struct BadgeLabel {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub size: f64,
    pub bold: bool,
    pub ink: Rgba,
}

/// The badge label of `frame`'s picture in `width` × `height`, when the picture has a badge.
pub fn badge_label(
    frame: &PreviewFrame,
    drawn: &DrawnValues,
    scheme: ColorScheme,
    width: f64,
    height: f64,
) -> Option<BadgeLabel> {
    let plan = picture_plan_settled(frame, drawn, width, height)?;
    plan_badge(&plan, &palette_of(drawn, scheme))
}

/// The badge label of `plan` in the colours of `palette`, when the plan has a badge.
pub fn plan_badge(plan: &PicturePlan, palette: &PreviewPalette) -> Option<BadgeLabel> {
    let badge = plan.badge.as_ref()?;
    let scale = plan.fit.scale;
    let pill = badge.width();
    Some(BadgeLabel {
        x: plan.fit.left + scale * (badge.corner.0 - pill),
        y: plan.fit.top + scale * (badge.corner.1 - badge.height),
        width: scale * pill,
        height: scale * badge.height,
        size: scale * badge.text_size,
        bold: !matches!(badge.weight, Weight::Regular),
        ink: Rgba::from_preview(palette.color(badge.ink), 1.0),
        text: badge.label.clone(),
    })
}

/// The strokes of `plan`, in the ends the geometry declares.
fn diagram_body(plan: &DiagramPlan) -> String {
    let fit = plan.fit;
    let geometry = &plan.geometry;
    let color = Rgba::from_preview(plan.stroke, 1.0);
    let ends = match geometry.line_ends {
        LineEnds::Round => " stroke-linecap=\"round\" stroke-linejoin=\"round\"",
        LineEnds::Sharp => "",
    };
    let attrs = format!("{}{ends}", stroke(color, fit.length(geometry.stroke)));
    let at = |x: i16, y: i16| {
        let (x, y) = fit.point(x, y);
        format!("{x:.3},{y:.3}")
    };
    let mut body = String::new();
    for shape in geometry.shapes {
        match *shape {
            Shape::Frame { x, y, w, h, dashed } => {
                let (left, top) = fit.point(x, y);
                let dash = if dashed {
                    format!(
                        " stroke-dasharray=\"{0:.3} {0:.3}\"",
                        fit.length(geometry.dash)
                    )
                } else {
                    String::new()
                };
                let _ = write!(
                    body,
                    "<rect x=\"{left:.3}\" y=\"{top:.3}\" width=\"{:.3}\" height=\"{:.3}\" rx=\"{:.3}\" {attrs}{dash}/>",
                    fit.length(f64::from(w)),
                    fit.length(f64::from(h)),
                    fit.length(geometry.frame_radius)
                );
            }
            Shape::Line(pts) | Shape::Closed(pts) => {
                let tag = if matches!(shape, Shape::Closed(_)) {
                    "polygon"
                } else {
                    "polyline"
                };
                let list: Vec<_> = pts.iter().map(|&(x, y)| at(x, y)).collect();
                let _ = write!(body, "<{tag} points=\"{}\" {attrs}/>", list.join(" "));
            }
        }
    }
    body
}

/// The diagram `geometry` in `width` × `height`, in the stroke the core picks for `scheme`.
pub fn diagram_svg(
    geometry: &DiagramGeometry,
    drawn: &DrawnValues,
    scheme: ColorScheme,
    width: f64,
    height: f64,
) -> String {
    let plan = diagram_plan(geometry, drawn, width, height, scheme == ColorScheme::Dark);
    document(width, height, &diagram_body(&plan))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preferences::pages::previews::layout_preview;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    fn count(svg: &str, tag: &str) -> usize {
        svg.matches(&format!("<{tag} ")).count()
    }

    #[test]
    fn diagram_draws_every_shape_of_its_geometry_with_core_stroke() {
        let geometry = RowDiagram::SwapOnDrag.geometry();
        let light = diagram_svg(
            &geometry,
            &DrawnValues::DEFAULT,
            ColorScheme::Light,
            72.0,
            48.0,
        );
        let dark = diagram_svg(
            &geometry,
            &DrawnValues::DEFAULT,
            ColorScheme::Dark,
            72.0,
            48.0,
        );
        let drawn = count(&light, "rect") + count(&light, "polyline") + count(&light, "polygon");
        assert_eq!(drawn, geometry.shapes.len());
        assert_ne!(light, dark, "stroke follows the scheme");
    }

    #[test]
    fn miniature_draws_a_cell_per_window_and_follows_the_scheme() {
        use tessera_ui::preview::PreviewRect;
        use tessera_ui::toolkit::component::{Miniature, MiniaturePiece};
        let piece = |x, main| MiniaturePiece {
            window: None,
            rect: PreviewRect {
                x,
                y: 0.1,
                width: 0.4,
                height: 0.8,
            },
            letter: "K".into(),
            main,
        };
        let miniature = Miniature {
            layout: LayoutId::Tall,
            tiled: vec![piece(0.05, true), piece(0.55, false)],
            floating: vec![],
            hidden: 0,
            picture_aspect: None,
        };
        let drawn = DrawnValues::DEFAULT;
        let light = miniature_svg(&miniature, &drawn, ColorScheme::Light, 200.0, 120.0).unwrap();
        let dark = miniature_svg(&miniature, &drawn, ColorScheme::Dark, 200.0, 120.0).unwrap();
        assert!(count(&light, "rect") >= 2, "{light}");
        assert!(light.contains(">K</text>"));
        assert_ne!(light, dark);
        assert!(miniature_svg(&miniature, &drawn, ColorScheme::Light, 0.0, 0.0).is_none());
    }

    #[test]
    fn dashed_frame_is_dashed() {
        let geometry = RowDiagram::PointerFollowsFocus.geometry();
        let has_dashed = geometry
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Frame { dashed: true, .. }));
        let svg = diagram_svg(
            &geometry,
            &DrawnValues::DEFAULT,
            ColorScheme::Light,
            72.0,
            48.0,
        );
        assert_eq!(svg.contains("stroke-dasharray"), has_dashed);
    }

    #[test]
    fn layout_preview_paints_windows_in_the_palette_of_the_scheme() {
        let node = layout_preview(
            &NodeId::root(Surface::Preferences),
            "k",
            LayoutId::TwoPane,
            &DrawnValues::DEFAULT,
        );
        let frame = node.preview.expect("layout preview declares a frame");
        let width = frame.cap_width.unwrap_or(480.0);
        let height = width * frame.aspect;
        let light = preview_svg(
            &frame,
            &DrawnValues::DEFAULT,
            ColorScheme::Light,
            width,
            height,
        )
        .expect("plan");
        let dark = preview_svg(
            &frame,
            &DrawnValues::DEFAULT,
            ColorScheme::Dark,
            width,
            height,
        )
        .expect("plan");
        let expected = frame
            .artwork(
                &DrawnValues::DEFAULT,
                false,
                false,
                width,
                height,
                tessera_ui::preview::artwork::Playback::Still,
            )
            .expect("neutral artwork");
        assert_eq!(
            light,
            expected.svg(),
            "WinUI must display the neutral picture"
        );
        assert!(count(&light, "rect") >= 2, "screen and windows are rects");
        assert_ne!(light, dark);
        let encoded = artwork_png(&expected, width, height).unwrap();
        let mut reader = png::Decoder::new(std::io::Cursor::new(encoded))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        let expected_pixels = expected.raster(info.width, info.height).unwrap();
        assert_eq!(&pixels[..info.buffer_size()], expected_pixels.rgba);
    }
}
