// SPDX-License-Identifier: Elastic-2.0
//! Independent Pro-owned SVG and glyph reference rendering for iced icon checks.

use super::masks::GridWindow;
use tessera_ui::Platform;
use tessera_ui::preview::artwork::Frame;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::paint::RectF;

#[derive(Clone, Copy)]
pub(super) enum ReferenceIcon {
    Glyph(&'static str),
    Svg(&'static [u8]),
}

/// The iced default relative line height (`LineHeight::Relative(1.3)` in
/// `iced_core`): the label line the icon row centers the icon in, at body size.
const ICED_LINE_FACTOR: f64 = 1.3;

/// Logical icon slot inside a navigation row, mirroring how the iced painter
/// places it: the button top-places its padded content (`iced_core`
/// `layout::positioned` moves content to the padding origin instead of
/// centering it), then the row centers the icon in the label line.
pub(super) fn expected_icon_window(row_frame: Rect, icon: ReferenceIcon) -> RectF {
    let side = f64::from(DesignValues::ICED_BODY_PX);
    let line = side * ICED_LINE_FACTOR;
    let pad = DrawnValues::DEFAULT.sidebar_item.padding;
    let x = f64::from(row_frame.x + pad.inline);
    let top = f64::from(row_frame.y + pad.block);
    match icon {
        ReferenceIcon::Svg(_) => RectF {
            x,
            y: top + (line - side) * 0.5,
            width: side,
            height: side,
        },
        ReferenceIcon::Glyph(_) => RectF {
            x,
            y: top,
            // The glyph widget keeps its measured line box: same font and size
            // as the label, so it fills the line and centers vacuously. The
            // slot stays body-wide; the advance must fit inside, and
            // `check_alignment` fails loudly while it does not.
            width: side,
            height: line,
        },
    }
}

/// Selected navigation fill RGB as an offscreen capture paints it in light/dark.
pub(super) fn selected_nav_fill_rgb(dark: bool) -> [u8; 3] {
    tessera_ui_iced::offscreen::selected_nav_paint(dark).0
}
/// Foreground ink RGB for a selected navigation row as an offscreen capture paints it.
pub(super) fn selected_nav_ink_rgb(dark: bool) -> [u8; 3] {
    tessera_ui_iced::offscreen::selected_nav_paint(dark).1
}

fn current_platform() -> Platform {
    if cfg!(target_os = "macos") {
        Platform::MacOs
    } else if cfg!(target_os = "windows") {
        Platform::Windows
    } else {
        Platform::Linux
    }
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Wraps the independent reference icon in a full-page SVG matching the logical
/// viewport so `Frame::raster_svg` applies zero outer centering or auto-fit drift.
pub(super) fn render_reference_crop(
    icon: ReferenceIcon,
    viewport: (u32, u32),
    placement: RectF,
    grid: GridWindow,
    dark: bool,
    scale: u32,
) -> Vec<f64> {
    // The macOS glyph rasterizes through the same hinter as the painter (see
    // below); the SVG text path stays as the fallback when the system face
    // is unavailable.
    if let ReferenceIcon::Glyph(glyph) = icon
        && matches!(current_platform(), Platform::MacOs)
        && let Some(coverage) = render_hinted_glyph_coverage(glyph, placement, grid, scale)
    {
        return coverage;
    }
    let [r, g, b] = selected_nav_ink_rgb(dark);
    let ink = format!("#{r:02x}{g:02x}{b:02x}");
    let body = match icon {
        ReferenceIcon::Svg(bytes) => {
            let raw = std::str::from_utf8(bytes).expect("reference SVG is UTF-8");
            let path = raw
                .split_once(" d=\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(d, _)| d)
                .expect("reference SVG carries path data");
            let sx = placement.width / 24.0;
            let sy = placement.height / 24.0;
            format!(
                "<g transform=\"translate({} {}) scale({} {})\"><path fill=\"{ink}\" d=\"{path}\"/></g>",
                placement.x, placement.y, sx, sy
            )
        }
        ReferenceIcon::Glyph(glyph) => {
            let size = DesignValues::ICED_BODY_PX;
            let escaped = xml_escape(glyph);
            match current_platform() {
                // The painter falls back to STIX Two Math for this glyph (its
                // widget advance, 817/1000 em, matches that face exactly), so
                // the reference names it outright instead of re-running the
                // fallback scan. cosmic-text centers the run's ascent+descent
                // in the line height (STIX asc 762 + desc 238 = em), so the
                // baseline sits half-leading below the face ascent.
                Platform::MacOs => format!(
                    "<text x=\"{}\" y=\"{}\" fill=\"{ink}\" font-family=\"STIX Two Math\" font-size=\"{size}\">{escaped}</text>",
                    placement.x,
                    placement.y
                        + 762.0 / 1000.0 * f64::from(size)
                        + (placement.height - f64::from(size)) / 2.0,
                ),
                _ => {
                    let face = DesignValues::iced_sans_face(current_platform());
                    let cx = placement.x + placement.width * 0.5;
                    let cy = placement.y + placement.height * 0.5;
                    format!(
                        "<text x=\"{cx}\" y=\"{cy}\" fill=\"{ink}\" font-family=\"{face}\" font-size=\"{size}\" text-anchor=\"middle\" dominant-baseline=\"central\">{escaped}</text>"
                    )
                }
            }
        }
    };
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">{body}</svg>",
        viewport.0, viewport.1, viewport.0, viewport.1
    );
    let thumb = Frame::raster_svg(&svg, viewport.0 * scale, viewport.1 * scale)
        .expect("independent reference SVG rasterizes");
    let x0 = (grid.x * scale) as usize;
    let y0 = (grid.y * scale) as usize;
    let w = (grid.width * scale) as usize;
    let h = (grid.height * scale) as usize;
    let mut coverage = Vec::with_capacity(w * h);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let alpha = thumb.rgba[(y * thumb.width + x) * 4 + 3];
            coverage.push(f64::from(alpha) / 255.0);
        }
    }
    coverage
}

/// Cosmic-text subpixel binning for the non-negative positions this reference
/// ever feeds it: quarters of a pixel, as in `SubpixelBin::new`.
fn subpixel_bin(pos: f32) -> (i32, f32) {
    debug_assert!(pos >= 0.0);
    let trunc = pos as i32;
    let fract = pos - trunc as f32;
    if fract < 0.125 {
        (trunc, 0.0)
    } else if fract < 0.375 {
        (trunc, 0.25)
    } else if fract < 0.625 {
        (trunc, 0.5)
    } else if fract < 0.875 {
        (trunc, 0.75)
    } else {
        (trunc + 1, 0.0)
    }
}

/// Rasterizes the macOS glyph reference with the same hinter the iced painter
/// uses, instead of the unhinted resvg text path above: at body size the CFF
/// hinter moves thin stems by whole pixels, far outside the identity bounds.
/// Returns `None` when the system face is unavailable, letting the caller fall
/// back to the SVG text reference.
fn render_hinted_glyph_coverage(
    glyph: &str,
    placement: RectF,
    grid: GridWindow,
    scale: u32,
) -> Option<Vec<f64>> {
    // The only face both stacks resolve for this glyph; loading it by path
    // keeps the reference independent of fontdb ordering.
    const STIX_TWO_MATH: &str = "/System/Library/Fonts/Supplemental/STIXTwoMath.otf";
    let bytes = std::fs::read(STIX_TWO_MATH).ok()?;
    let font = swash::FontRef::from_index(bytes.as_slice(), 0)?;
    let id = font.charmap().map(glyph.chars().next()?);
    if id == 0 {
        return None;
    }
    let s = scale as f32;
    let px = DesignValues::ICED_BODY_PX * s;
    // Mirrors cosmic-text `LayoutGlyph::physical` for this single-glyph run:
    // the pen starts at the widget origin, x keeps its fraction, y truncates.
    let (x_int, x_bin) = subpixel_bin(placement.x as f32 * s);
    let (y_int, y_bin) = subpixel_bin((placement.y as f32 * s).trunc());
    let mut context = swash::scale::ScaleContext::new();
    let mut scaler = context.builder(font).size(px).hint(true).build();
    let image = swash::scale::Render::new(&[swash::scale::Source::Outline])
        .format(swash::zeno::Format::Alpha)
        .offset(swash::zeno::Vector::new(x_bin, y_bin))
        .render(&mut scaler, id)?;
    // The baseline the painter centers in the line, in logical pixels; the
    // blit rounds it exactly like `iced_tiny_skia` does.
    let ascent = 762.0 / 1000.0 * DesignValues::ICED_BODY_PX;
    let descent = 238.0 / 1000.0 * DesignValues::ICED_BODY_PX;
    let line = DesignValues::ICED_BODY_PX * 1.3;
    let line_y = (line - (ascent + descent)) / 2.0 + ascent;
    let at_x = x_int + image.placement.left;
    let at_y = y_int - image.placement.top + (line_y * s).round() as i32;
    let x0 = grid.x as i32 * scale as i32;
    let y0 = grid.y as i32 * scale as i32;
    let w = grid.width as usize * scale as usize;
    let h = grid.height as usize * scale as usize;
    let mut coverage = vec![0.0; w * h];
    for (i, alpha) in image.data.iter().enumerate() {
        let dx = i as i32 % image.placement.width as i32;
        let dy = i as i32 / image.placement.width as i32;
        let gx = at_x + dx - x0;
        let gy = at_y + dy - y0;
        if gx >= 0 && gy >= 0 && gx < w as i32 && gy < h as i32 {
            coverage[gy as usize * w + gx as usize] = f64::from(*alpha) / 255.0;
        }
    }
    Some(coverage)
}

/// Maximum relative mass error for the glyph cross-scale check. Hinting snaps
/// stems per size, so a 16 px raster and a downsampled 32 px raster of the same
/// CFF glyph genuinely differ; the shared `masks` bound assumes
/// scale-invariant outlines and only fits unhinted SVG paths. Measured
/// controls for the FreeActivate glyph (STIX Two Math at body 16, advance
/// 817/1000 em, masses 46.75 vs 47.01, best rigid shift zero, FreeType
/// hinted-vs-unhinted abs 38.9, painter-vs-hinted abs 9.4) put the painter's
/// own cross-scale rel at 0.173; 0.25 keeps headroom for hinter variance while
/// still rejecting gross regressions (a shifted or substituted glyph scores
/// near 0.5 and above). The mean-abs bound stays 0.05, as in `masks`.
const GLYPH_MAX_RELATIVE_MASS_ERROR: f64 = 0.25;

/// Mean absolute error bound shared with `masks`: the glyph check tightens
/// only the relative term.
const GLYPH_MAX_MEAN_ABS_ERROR: f64 = 0.05;

/// Confidence thresholds shared with `masks`: unchanged strictness.
const GLYPH_FG_CONFIDENCE: f64 = 0.95;
const GLYPH_BG_CONFIDENCE: f64 = 0.05;
const GLYPH_CONTOUR_THRESHOLD: f64 = 0.5;

fn glyph_coverage_crop(
    image: &Thumbnail,
    grid: GridWindow,
    scale: u32,
    dark: bool,
) -> Result<Vec<f64>, String> {
    let bg = selected_nav_fill_rgb(dark).map(|c| f64::from(c) / 255.0);
    let fg = selected_nav_ink_rgb(dark).map(|c| f64::from(c) / 255.0);
    let dir = [fg[0] - bg[0], fg[1] - bg[1], fg[2] - bg[2]];
    let denom = dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2];
    if denom <= f64::EPSILON {
        return Err("zero contrast between foreground and background".to_owned());
    }
    let x0 = (grid.x * scale) as usize;
    let y0 = (grid.y * scale) as usize;
    let w = (grid.width * scale) as usize;
    let h = (grid.height * scale) as usize;
    let mut out = Vec::with_capacity(w * h);
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let idx = (y * image.width + x) * 4;
            let pr = f64::from(image.rgba[idx]) / 255.0;
            let pg = f64::from(image.rgba[idx + 1]) / 255.0;
            let pb = f64::from(image.rgba[idx + 2]) / 255.0;
            let dot = (pr - bg[0]) * dir[0] + (pg - bg[1]) * dir[1] + (pb - bg[2]) * dir[2];
            out.push((dot / denom).clamp(0.0, 1.0));
        }
    }
    Ok(out)
}

fn glyph_downsample_2x(crop_2x: &[f64], w1: usize, h1: usize) -> Vec<f64> {
    let w2 = w1 * 2;
    let mut out = Vec::with_capacity(w1 * h1);
    for y in 0..h1 {
        for x in 0..w1 {
            let a = crop_2x[(y * 2) * w2 + (x * 2)];
            let b = crop_2x[(y * 2) * w2 + (x * 2 + 1)];
            let c = crop_2x[(y * 2 + 1) * w2 + (x * 2)];
            let d = crop_2x[(y * 2 + 1) * w2 + (x * 2 + 1)];
            out.push((a + b + c + d) * 0.25);
        }
    }
    out
}

fn glyph_contour_band(reference: &[f64], width: usize, height: usize) -> Vec<bool> {
    let binary = |x: isize, y: isize| -> bool {
        if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
            return false;
        }
        reference[y as usize * width + x as usize] >= GLYPH_CONTOUR_THRESHOLD
    };
    let mut edge = vec![false; width * height];
    for y in 0..height as isize {
        for x in 0..width as isize {
            let here = binary(x, y);
            let touches_other = binary(x - 1, y) != here
                || binary(x + 1, y) != here
                || binary(x, y - 1) != here
                || binary(x, y + 1) != here;
            edge[y as usize * width + x as usize] = touches_other;
        }
    }
    let mut band = vec![false; width * height];
    for y in 0..height as isize {
        for x in 0..width as isize {
            let mut near = false;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = x + dx;
                    let ny = y + dy;
                    if nx >= 0
                        && ny >= 0
                        && nx < width as isize
                        && ny < height as isize
                        && edge[ny as usize * width + nx as usize]
                    {
                        near = true;
                    }
                }
            }
            band[y as usize * width + x as usize] = near;
        }
    }
    band
}

fn glyph_compare_maps(
    actual: &[f64],
    reference: &[f64],
    width: usize,
    height: usize,
) -> Result<(), String> {
    let total = width * height;
    assert_eq!(actual.len(), total);
    assert_eq!(reference.len(), total);
    let band = glyph_contour_band(reference, width, height);
    let mut abs_err = 0.0;
    let mut actual_mass = 0.0;
    let mut ref_mass = 0.0;
    for i in 0..total {
        let a = actual[i];
        let r = reference[i];
        abs_err += (a - r).abs();
        actual_mass += a;
        ref_mass += r;
        let confident_disagreement = (a >= GLYPH_FG_CONFIDENCE && r <= GLYPH_BG_CONFIDENCE)
            || (a <= GLYPH_BG_CONFIDENCE && r >= GLYPH_FG_CONFIDENCE);
        if !band[i] && confident_disagreement {
            return Err(format!(
                "confident mismatch outside contour band at pixel {i}: actual={a:.3}, ref={r:.3}"
            ));
        }
    }
    let max_mass = actual_mass.max(ref_mass);
    if max_mass <= f64::EPSILON || actual_mass <= f64::EPSILON {
        return Err("blank icon crop".to_owned());
    }
    let mae = abs_err / total as f64;
    let rel = abs_err / max_mass;
    if mae > GLYPH_MAX_MEAN_ABS_ERROR || rel > GLYPH_MAX_RELATIVE_MASS_ERROR {
        return Err(format!(
            "coverage mismatch: mae={mae:.4} (max {GLYPH_MAX_MEAN_ABS_ERROR}), rel={rel:.4} (max {GLYPH_MAX_RELATIVE_MASS_ERROR})"
        ));
    }
    Ok(())
}

/// Cross-scale agreement for a hinted glyph icon, with the glyph's own
/// relative bound (see `GLYPH_MAX_RELATIVE_MASS_ERROR`). SVG icons keep the
/// shared `masks::compare_scale_consistency` bound.
pub(super) fn compare_glyph_scale_consistency(
    image_1x: &Thumbnail,
    image_2x: &Thumbnail,
    grid: GridWindow,
    dark: bool,
) -> Result<(), String> {
    let map_1x = glyph_coverage_crop(image_1x, grid, 1, dark)?;
    let map_2x = glyph_coverage_crop(image_2x, grid, 2, dark)?;
    let avg_2x = glyph_downsample_2x(&map_2x, grid.width as usize, grid.height as usize);
    glyph_compare_maps(&avg_2x, &map_1x, grid.width as usize, grid.height as usize)
}
