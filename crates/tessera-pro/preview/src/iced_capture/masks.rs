// SPDX-License-Identifier: Elastic-2.0
//! Page-anchored crop grid, coverage extraction, and unchanged AA shape bounds.

use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::paint::RectF;

use super::reference::{selected_nav_fill_rgb, selected_nav_ink_rgb};

const MAX_MEAN_ABS_ERROR: f64 = 0.05;
const MAX_RELATIVE_MASS_ERROR: f64 = 0.10;
const FG_CONFIDENCE: f64 = 0.95;
const BG_CONFIDENCE: f64 = 0.05;
const CONTOUR_THRESHOLD: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct GridWindow {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

/// Computes the fixed integer 1x page-anchored crop window from `expected`.
pub(super) fn crop_grid(expected: RectF, viewport: (u32, u32)) -> GridWindow {
    let x0 = expected.x.floor() as i64;
    let y0 = expected.y.floor() as i64;
    let x1 = (expected.x + expected.width).ceil() as i64;
    let y1 = (expected.y + expected.height).ceil() as i64;
    assert!(x0 >= 0 && y0 >= 0, "crop window starts outside viewport");
    assert!(
        x1 > x0 && y1 > y0 && x1 <= i64::from(viewport.0) && y1 <= i64::from(viewport.1),
        "crop window must stay inside viewport"
    );
    GridWindow {
        x: x0 as u32,
        y: y0 as u32,
        width: (x1 - x0) as u32,
        height: (y1 - y0) as u32,
    }
}

/// Requires identical logical icon bounds across 1x and 2x inside `grid`.
pub(super) fn check_alignment(
    bounds_1x: RectF,
    bounds_2x: RectF,
    expected: RectF,
    grid: GridWindow,
) -> Result<(), String> {
    if bounds_1x != bounds_2x {
        return Err(format!(
            "icon bounds differ across scales: 1x={bounds_1x:?}, 2x={bounds_2x:?}"
        ));
    }
    if bounds_1x.width <= 0.0 || bounds_1x.height <= 0.0 {
        return Err(format!("non-positive observed icon bounds: {bounds_1x:?}"));
    }
    let gx0 = f64::from(grid.x);
    let gy0 = f64::from(grid.y);
    let gx1 = gx0 + f64::from(grid.width);
    let gy1 = gy0 + f64::from(grid.height);
    let inside = bounds_1x.x >= gx0
        && bounds_1x.y >= gy0
        && bounds_1x.x + bounds_1x.width <= gx1
        && bounds_1x.y + bounds_1x.height <= gy1;
    if !inside {
        return Err(format!(
            "observed icon bounds {bounds_1x:?} fall outside fixed crop window {grid:?} (expected {expected:?})"
        ));
    }
    Ok(())
}

fn coverage_crop(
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

fn downsample_2x(crop_2x: &[f64], w1: usize, h1: usize) -> Vec<f64> {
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

fn contour_band(reference: &[f64], width: usize, height: usize) -> Vec<bool> {
    let binary = |x: isize, y: isize| -> bool {
        if x < 0 || y < 0 || x >= width as isize || y >= height as isize {
            return false;
        }
        reference[y as usize * width + x as usize] >= CONTOUR_THRESHOLD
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

fn compare_maps(
    actual: &[f64],
    reference: &[f64],
    width: usize,
    height: usize,
) -> Result<(), String> {
    let total = width * height;
    assert_eq!(actual.len(), total);
    assert_eq!(reference.len(), total);
    let band = contour_band(reference, width, height);
    let mut abs_err = 0.0;
    let mut actual_mass = 0.0;
    let mut ref_mass = 0.0;
    for i in 0..total {
        let a = actual[i];
        let r = reference[i];
        abs_err += (a - r).abs();
        actual_mass += a;
        ref_mass += r;
        let confident_disagreement = (a >= FG_CONFIDENCE && r <= BG_CONFIDENCE)
            || (a <= BG_CONFIDENCE && r >= FG_CONFIDENCE);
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
    if mae > MAX_MEAN_ABS_ERROR || rel > MAX_RELATIVE_MASS_ERROR {
        return Err(format!(
            "coverage mismatch: mae={mae:.4} (max {MAX_MEAN_ABS_ERROR}), rel={rel:.4} (max {MAX_RELATIVE_MASS_ERROR})"
        ));
    }
    Ok(())
}

pub(super) fn compare_identity(
    image: &Thumbnail,
    grid: GridWindow,
    scale: u32,
    reference: &[f64],
    dark: bool,
) -> Result<(), String> {
    let actual = coverage_crop(image, grid, scale, dark)?;
    compare_maps(
        &actual,
        reference,
        (grid.width * scale) as usize,
        (grid.height * scale) as usize,
    )
}

pub(super) fn compare_scale_consistency(
    image_1x: &Thumbnail,
    image_2x: &Thumbnail,
    grid: GridWindow,
    dark: bool,
) -> Result<(), String> {
    let map_1x = coverage_crop(image_1x, grid, 1, dark)?;
    let map_2x = coverage_crop(image_2x, grid, 2, dark)?;
    let avg_2x = downsample_2x(&map_2x, grid.width as usize, grid.height as usize);
    compare_maps(&avg_2x, &map_1x, grid.width as usize, grid.height as usize)
}

pub(super) fn clear_crop_to_fill(image: &mut Thumbnail, grid: GridWindow, scale: u32, dark: bool) {
    let [r, g, b] = selected_nav_fill_rgb(dark);
    let x0 = (grid.x * scale) as usize;
    let y0 = (grid.y * scale) as usize;
    let w = (grid.width * scale) as usize;
    let h = (grid.height * scale) as usize;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            let idx = (y * image.width + x) * 4;
            image.rgba[idx..idx + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
}

pub(super) fn paint_wrong_bar(image: &mut Thumbnail, grid: GridWindow, scale: u32, dark: bool) {
    clear_crop_to_fill(image, grid, scale, dark);
    let [r, g, b] = selected_nav_ink_rgb(dark);
    // Fix the bar in logical pixels once, then scale it: re-dividing per scale
    // rounds the 1x and 2x edges to different pixels and breaks cross-scale agreement.
    let s = scale as usize;
    let (bx0, bx1) = (
        grid.x as usize + grid.width as usize / 6,
        grid.x as usize + grid.width as usize * 5 / 6,
    );
    let (by0, by1) = (
        grid.y as usize + grid.height as usize / 3,
        grid.y as usize + grid.height as usize * 2 / 3,
    );
    for y in (by0 * s)..(by1 * s) {
        for x in (bx0 * s)..(bx1 * s) {
            let idx = (y * image.width + x) * 4;
            image.rgba[idx..idx + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
}

/// Replaces the icon crop with a vertically flipped copy of its own ink,
/// preserving total mass, bounding extent, metadata, and surrounding pixels.
pub(super) fn flip_crop_vertically(image: &mut Thumbnail, grid: GridWindow, scale: u32) {
    let x0 = (grid.x * scale) as usize;
    let y0 = (grid.y * scale) as usize;
    let w = (grid.width * scale) as usize;
    let h = (grid.height * scale) as usize;
    for y in 0..(h / 2) {
        let top = (y0 + y) * image.width + x0;
        let bot = (y0 + h - 1 - y) * image.width + x0;
        for x in 0..w {
            let a = (top + x) * 4;
            let b = (bot + x) * 4;
            for c in 0..4 {
                image.rgba.swap(a + c, b + c);
            }
        }
    }
}

#[test]
fn iced_capture_mask_controls_preserve_bounds() {
    let w = 8;
    let h = 8;
    let mut a = vec![0.0; w * h];
    for y in 2..6 {
        for x in 2..6 {
            a[y * w + x] = 1.0;
        }
    }
    assert!(compare_maps(&a, &a, w, h).is_ok());

    let mut shifted = vec![0.0; w * h];
    for y in 2..6 {
        for x in 4..8 {
            shifted[y * w + x] = 1.0;
        }
    }
    assert!(compare_maps(&shifted, &a, w, h).is_err());
}
