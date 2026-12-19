// SPDX-License-Identifier: GPL-3.0-or-later
//! SVG rendering for preview scenes.
//!
//! Generates deterministic SVG animations from a preview scene, with no
//! `<text>` or `<script>`. SMIL animates position and size separately, so
//! corners and strokes keep their shape while a window moves. Colors live in a
//! `<style>` block that follows the reader's color scheme.
//!
//! Without SMIL support the attributes alone draw the finished arrangement.

use std::fmt::Write;

use crate::preview::{EASING, PreviewPalette, PreviewRect, PreviewScene, WindowColors};
use crate::toolkit::drawn::{DrawnValues, PreviewValues, SchemeValues, TitleBarValues};

/// Pixel size of the rendered image, twice the logical size.
pub(super) const PIXEL_SCALE: u32 = 2;

/// Spline of a segment that holds still.
const LINEAR_SPLINE: &str = "0 0 1 1";

/// One point of a window's timeline.
#[derive(Clone, Copy)]
struct Keyframe {
    ms: u32,
    rect: PreviewRect,
    opacity: f64,
    /// Whether the segment that ends here follows the easing curve.
    eased: bool,
}

/// The CSS of one kind of window.
fn window_css(selector: &str, colors: WindowColors) -> String {
    format!(
        ".{selector}>rect{{fill:{};stroke:{}}}.{selector}>.line{{fill:{dots}}}",
        colors.fill.hex(),
        colors.stroke.hex(),
        dots = colors.dots.hex()
    )
}

/// The CSS of the two kinds of window of a palette.
fn windows_css(palette: &PreviewPalette) -> String {
    format!(
        "{}{}",
        window_css("window", palette.window),
        window_css("accent", palette.accent)
    )
}

/// The CSS of a whole palette.
pub(super) fn palette_css(palette: &PreviewPalette) -> String {
    format!(
        ".canvas{{fill:{};stroke:{}}}{}",
        palette.canvas.hex(),
        palette.canvas_stroke.hex(),
        windows_css(palette)
    )
}

/// The CSS of a layout picture: its screen is the theme's ink at `picture.canvas_ink`, with no
/// outline, as the picture plan draws it.
fn picture_css(values: &DrawnValues, palette: &PreviewPalette) -> String {
    format!(
        ".canvas{{fill:{};fill-opacity:{};stroke:none}}{}",
        palette.ink.hex(),
        values.picture.canvas_ink,
        windows_css(palette)
    )
}

/// The colors of one scheme of `values`.
pub(super) fn scheme(values: &DrawnValues, dark: bool) -> &SchemeValues {
    if dark { &values.dark } else { &values.light }
}

/// The CSS of `values`' light scheme, then its dark scheme under the reader's preference.
pub(super) fn both_schemes(
    values: &DrawnValues,
    css: impl Fn(&PreviewPalette) -> String,
) -> String {
    format!(
        "{}@media (prefers-color-scheme:dark){{{}}}",
        css(&values.light.preview),
        css(&values.dark.preview)
    )
}

/// The timeline of window `index`, from the start of the loop to its end.
fn keyframes(scene: &PreviewScene, index: usize) -> Option<Vec<Keyframe>> {
    let window = scene.windows.get(index)?;
    let entry = scene.entry_rect(index)?;
    let mut rect = entry;
    let mut frames = vec![Keyframe {
        ms: 0,
        rect,
        opacity: 0.0,
        eased: false,
    }];

    for step in index..scene.windows.len() {
        let start = scene.windows.get(step)?.enter_delay_ms;
        if start > frames.last()?.ms {
            frames.push(Keyframe {
                ms: start,
                rect,
                opacity: frames.last()?.opacity,
                eased: false,
            });
        }
        rect = scene.step_rect(step, index)?;
        frames.push(Keyframe {
            ms: start + scene.enter_ms,
            rect,
            opacity: 1.0,
            eased: true,
        });
    }

    let exit_start = scene.exit_start_ms().max(window.enter_delay_ms);
    frames.push(Keyframe {
        ms: exit_start,
        rect,
        opacity: 1.0,
        eased: false,
    });
    frames.push(Keyframe {
        ms: scene.loop_ms(),
        rect,
        opacity: 0.0,
        eased: true,
    });

    Some(frames)
}

/// The attributes every animation of a window shares.
fn timing_attributes(scene: &PreviewScene, frames: &[Keyframe]) -> String {
    let loop_ms = f64::from(scene.loop_ms().max(1));
    let times = frames
        .iter()
        .map(|frame| format!("{:.4}", f64::from(frame.ms) / loop_ms))
        .collect::<Vec<_>>()
        .join(";");
    let [x1, y1, x2, y2] = EASING;
    let eased = format!("{x1} {y1} {x2} {y2}");
    let splines = frames
        .iter()
        .skip(1)
        .map(|frame| {
            if frame.eased {
                eased.as_str()
            } else {
                LINEAR_SPLINE
            }
        })
        .collect::<Vec<_>>()
        .join(";");

    format!(
        r#"dur="{:.3}s" calcMode="spline" keyTimes="{times}" keySplines="{splines}" repeatCount="indefinite""#,
        loop_ms / 1000.0
    )
}

/// One `values` list, built from each keyframe.
fn values(frames: &[Keyframe], value: impl Fn(&Keyframe) -> String) -> String {
    frames.iter().map(value).collect::<Vec<_>>().join(";")
}

/// Writes one window: a group that moves, with a body that resizes.
fn write_window(
    out: &mut String,
    scene: &PreviewScene,
    index: usize,
    drawn: &DrawnValues,
    animated: bool,
) -> Option<()> {
    let PreviewValues {
        window_radius,
        window_stroke,
        title_bar,
        ..
    } = drawn.preview;
    let window = scene.windows.get(index)?;
    let frames = keyframes(scene, index)?;
    let timing = timing_attributes(scene, &frames);
    let last = scene.steps.len().checked_sub(1)?;
    let settled = scene.step_rect(last, index)?;
    let class = if window.accent { "accent" } else { "window" };

    let _ = writeln!(
        out,
        r#"  <g class="{class}" transform="translate({:.2} {:.2})">"#,
        settled.x, settled.y
    );
    if animated {
        let _ = writeln!(
            out,
            r#"    <animate attributeName="opacity" {timing} values="{}"/>"#,
            values(&frames, |frame| format!("{}", frame.opacity))
        );
        let _ = writeln!(
            out,
            r#"    <animateTransform attributeName="transform" type="translate" {timing} values="{}"/>"#,
            values(&frames, |frame| format!(
                "{:.2} {:.2}",
                frame.rect.x, frame.rect.y
            ))
        );
    }
    let _ = writeln!(
        out,
        r#"    <rect width="{:.2}" height="{:.2}" rx="{window_radius}" stroke-width="{window_stroke}">"#,
        settled.width, settled.height
    );
    if animated {
        let _ = writeln!(
            out,
            r#"      <animate attributeName="width" {timing} values="{}"/>"#,
            values(&frames, |frame| format!("{:.2}", frame.rect.width))
        );
        let _ = writeln!(
            out,
            r#"      <animate attributeName="height" {timing} values="{}"/>"#,
            values(&frames, |frame| format!("{:.2}", frame.rect.height))
        );
    }
    let _ = writeln!(out, "    </rect>");
    if settled.fits_title_bar(drawn) {
        let TitleBarValues {
            line_y,
            line_height,
            line_opacity,
            ..
        } = title_bar;
        let _ = writeln!(
            out,
            r#"    <rect class="line" x="{window_stroke}" y="{line_y}" width="{:.2}" height="{line_height}" opacity="{line_opacity}" stroke="none">"#,
            settled.width - 2.0 * window_stroke
        );
        if animated {
            let _ = writeln!(
                out,
                r#"      <animate attributeName="width" {timing} values="{}"/>"#,
                values(&frames, |frame| {
                    format!("{:.2}", frame.rect.width - 2.0 * window_stroke)
                })
            );
        }
        let _ = writeln!(out, "    </rect>");
    }
    let _ = writeln!(out, "  </g>");

    Some(())
}

/// Renders a deterministic animated SVG string for a given `PreviewScene`.
///
/// The rendered SVG:
/// - Has `viewBox` equal to `scene.area` (the 160×100 preview area)
/// - Contains one canvas `<rect>` and one `<g>` per window in `scene.windows`
/// - Contains no `<text>` or `<script>` elements
/// - Follows the reader's color scheme
/// - Shows the finished arrangement when SMIL is not available
pub fn render_svg(scene: &PreviewScene, values: &DrawnValues) -> String {
    render(
        scene,
        values,
        &both_schemes(values, |palette| picture_css(values, palette)),
        true,
    )
}

/// [`render_svg`] in one fixed color scheme: for a host whose SVG renderer ignores
/// `prefers-color-scheme` and draws SMIL mid-flight (QtSvg): the finished arrangement, light or
/// dark, without animation.
pub fn render_svg_with(scene: &PreviewScene, values: &DrawnValues, dark: bool) -> String {
    render(
        scene,
        values,
        &picture_css(values, &scheme(values, dark).preview),
        false,
    )
}

/// The picture of `scene` with `css` in its `<style>` block.
fn render(scene: &PreviewScene, values: &DrawnValues, css: &str, animated: bool) -> String {
    let canvas_radius = values.preview.canvas_radius;
    let mut out = String::with_capacity(8192);

    let area_x = scene.area.x();
    let area_y = scene.area.y();
    let area_w = scene.area.width();
    let area_h = scene.area.height();

    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{area_x} {area_y} {area_w} {area_h}" width="{}" height="{}">"#,
        area_w * PIXEL_SCALE,
        area_h * PIXEL_SCALE
    );
    let _ = writeln!(out, "  <style>{css}</style>");
    let _ = writeln!(
        out,
        r#"  <rect class="canvas" x="{}" y="{}" width="{}" height="{}" rx="{canvas_radius}"/>"#,
        area_x, area_y, area_w, area_h
    );

    for window in &scene.windows {
        let _ = write_window(&mut out, scene, window.index, values, animated);
    }

    let _ = writeln!(out, "</svg>");

    out
}
