// SPDX-License-Identifier: GPL-3.0-or-later
//! SVG still picture of the spacing preview.

use std::fmt::Write;

use super::svg::{PIXEL_SCALE, both_schemes, palette_css, scheme};
use crate::preview::SpacedWindow;
use crate::preview::{PreviewPalette, PreviewRect};

use crate::toolkit::drawn::{DrawnValues, PreviewValues};

/// [`palette_css`] plus the panel bar of the spacing preview.
fn spacing_palette_css(palette: &PreviewPalette) -> String {
    format!(
        "{}.bar{{fill:{}}}",
        palette_css(palette),
        palette.canvas_stroke.hex()
    )
}

/// A still picture of the spacing preview: three core-positioned windows, colored by their
/// declared accent roles, and, when `panel_bar` holds, the desktop bar. Follows reader scheme.
pub fn render_spacing_windows_svg(
    windows: &[SpacedWindow; 3],
    panel_bar: bool,
    values: &DrawnValues,
) -> String {
    render_spacing_windows(
        windows,
        panel_bar,
        values,
        &both_schemes(values, spacing_palette_css),
    )
}

/// [`render_spacing_windows_svg`] in one fixed scheme, for hosts that ignore `prefers-color-scheme`.
pub fn render_spacing_windows_svg_with(
    windows: &[SpacedWindow; 3],
    panel_bar: bool,
    values: &DrawnValues,
    dark: bool,
) -> String {
    render_spacing_windows(
        windows,
        panel_bar,
        values,
        &spacing_palette_css(&scheme(values, dark).preview),
    )
}

/// A still picture of the supplied rectangles; the first window uses accent colors.
pub fn render_spacing_svg(
    windows: &[PreviewRect; 3],
    panel_bar: bool,
    values: &DrawnValues,
) -> String {
    render_spacing(
        windows,
        panel_bar,
        values,
        &both_schemes(values, spacing_palette_css),
    )
}

/// [`render_spacing_svg`] in one fixed color scheme, for a host whose SVG renderer ignores
/// `prefers-color-scheme` (QtSvg).
pub fn render_spacing_svg_with(
    windows: &[PreviewRect; 3],
    panel_bar: bool,
    values: &DrawnValues,
    dark: bool,
) -> String {
    render_spacing(
        windows,
        panel_bar,
        values,
        &spacing_palette_css(&scheme(values, dark).preview),
    )
}
fn render_spacing_windows(
    windows: &[SpacedWindow; 3],
    panel_bar: bool,
    values: &DrawnValues,
    css: &str,
) -> String {
    let PreviewValues {
        area,
        canvas_radius,
        window_radius,
        window_stroke,
        ..
    } = values.preview;
    let (w, h) = (f64::from(area.width()), f64::from(area.height()));
    let half = window_stroke / 2.0;
    let bar = values.screen.bar_logical;
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{}" height="{}">"#,
        area.width() * PIXEL_SCALE,
        area.height() * PIXEL_SCALE
    );
    let _ = writeln!(out, "  <style>{css}</style>");
    let _ = writeln!(
        out,
        r#"  <rect class="canvas" x="{half}" y="{half}" width="{}" height="{}" rx="{canvas_radius}" stroke-width="{window_stroke}"/>"#,
        w - window_stroke,
        h - window_stroke
    );
    for SpacedWindow { rect: r, accent } in windows {
        let class = if *accent { "accent" } else { "window" };
        let _ = writeln!(
            out,
            r#"  <g class="{class}"><rect x="{}" y="{}" width="{}" height="{}" rx="{window_radius}" stroke-width="{window_stroke}"/></g>"#,
            r.x + half,
            r.y + half,
            (r.width - window_stroke).max(1.0),
            (r.height - window_stroke).max(1.0)
        );
    }
    if panel_bar {
        let _ = writeln!(
            out,
            r#"  <path class="bar" d="M{half} {bar}V{canvas_radius}A{canvas_radius} {canvas_radius} 0 0 1 {} {half}H{}A{canvas_radius} {canvas_radius} 0 0 1 {} {canvas_radius}V{bar}Z"/>"#,
            half + canvas_radius,
            w - half - canvas_radius,
            w - half
        );
    }
    let _ = writeln!(out, "</svg>");
    out
}

fn render_spacing(
    windows: &[PreviewRect; 3],
    panel_bar: bool,
    values: &DrawnValues,
    css: &str,
) -> String {
    let PreviewValues {
        area,
        canvas_radius,
        window_radius,
        window_stroke,
        ..
    } = values.preview;
    let (w, h) = (f64::from(area.width()), f64::from(area.height()));
    let half = window_stroke / 2.0;
    let bar = values.screen.bar_logical;
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{}" height="{}">"#,
        area.width() * PIXEL_SCALE,
        area.height() * PIXEL_SCALE
    );
    let _ = writeln!(out, "  <style>{css}</style>");
    let _ = writeln!(
        out,
        r#"  <rect class="canvas" x="{half}" y="{half}" width="{}" height="{}" rx="{canvas_radius}" stroke-width="{window_stroke}"/>"#,
        w - window_stroke,
        h - window_stroke
    );
    for (index, r) in windows.iter().enumerate() {
        let class = if index == 0 { "accent" } else { "window" };
        let _ = writeln!(
            out,
            r#"  <g class="{class}"><rect x="{}" y="{}" width="{}" height="{}" rx="{window_radius}" stroke-width="{window_stroke}"/></g>"#,
            r.x + half,
            r.y + half,
            (r.width - window_stroke).max(1.0),
            (r.height - window_stroke).max(1.0)
        );
    }
    if panel_bar {
        // The top of the canvas, with the canvas's rounded corners.
        let _ = writeln!(
            out,
            r#"  <path class="bar" d="M{half} {bar}V{canvas_radius}A{canvas_radius} {canvas_radius} 0 0 1 {} {half}H{}A{canvas_radius} {canvas_radius} 0 0 1 {} {canvas_radius}V{bar}Z"/>"#,
            half + canvas_radius,
            w - half - canvas_radius,
            w - half
        );
    }
    let _ = writeln!(out, "</svg>");
    out
}
