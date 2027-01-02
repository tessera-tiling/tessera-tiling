// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preview::{CellKind, ThumbnailCell, thumbnail_plan};
use tessera_ui_test_support::assert_eq;

/// The ink of `label` in the disc around `centre`, in pixels from that centre: left, right, top
/// and bottom.
fn ink(
    image: &Thumbnail,
    label: &ArtworkLabel,
    paper: PreviewColor,
    (cx, cy): (f64, f64),
    radius: f64,
) -> Option<[f64; 4]> {
    let mut bounds = None;
    for y in (cy - radius) as usize..(cy + radius) as usize {
        for x in (cx - radius) as usize..(cx + radius) as usize {
            let dx = x as f64 + 0.5 - cx;
            let dy = y as f64 + 0.5 - cy;
            let red = image.rgba[4 * (y * image.width + x)];
            if dx * dx + dy * dy <= radius * radius
                && red.abs_diff(label.color.0) < red.abs_diff(paper.0)
            {
                let [left, right, top, bottom] = bounds.unwrap_or([dx, dx, dy, dy]);
                bounds = Some([left.min(dx), right.max(dx), top.min(dy), bottom.max(dy)]);
            }
        }
    }
    bounds
}

/// Whether there is ink and its centre is at most one pixel from the centre of the disc.
fn centred(ink: Option<[f64; 4]>) -> bool {
    ink.is_some_and(|[left, right, top, bottom]| {
        left < right && top < bottom && (left + right).abs() <= 2. && (top + bottom).abs() <= 2.
    })
}

#[test]
fn area_window_initials_are_centred_in_their_discs() {
    let drawn = &DrawnValues::DEFAULT;
    let cell = |x, kind, letter: &str| ThumbnailCell {
        window: None,
        rect: PreviewRect {
            x,
            y: 10.,
            width: 40.,
            height: 80.,
        },
        letter: letter.into(),
        kind,
    };
    let cells = [
        cell(10., CellKind::Main, "P"),
        cell(60., CellKind::Floating, "T"),
        cell(110., CellKind::Tiled, "G"),
    ];
    let plan = thumbnail_plan(&cells, 0, drawn, 160., 100., None).unwrap();
    for palette in [&drawn.light.preview, &drawn.dark.preview] {
        let frame = plan.artwork(palette);
        let labels = frame.labels();
        assert_eq!(labels.len(), cells.len());
        let moved = frame
            .svg()
            .replace("<text ", r#"<text transform="translate(0 -2)" "#);
        let missing = frame.svg().replace("<text ", r#"<text opacity="0" "#);
        for scale in [1, 2] {
            let raster = |svg: &str| Frame::raster_svg(svg, 160 * scale, 100 * scale).unwrap();
            let image = raster(frame.svg());
            let controls = [raster(&moved), raster(&missing)];
            for (label, cell) in labels.iter().zip(&cells) {
                assert_eq!(label.weight, drawn.thumbnail.letter_weight.css());
                let rect = cell.rect;
                let scale = f64::from(scale);
                let centre = (
                    (rect.x + rect.width / 2.) * scale,
                    (rect.y + rect.height / 2.) * scale,
                );
                let ink = |image| {
                    ink(
                        image,
                        label,
                        palette.canvas,
                        centre,
                        label.size * scale * 0.6,
                    )
                };
                let bounds = ink(&image);
                assert!(centred(bounds), "{} at {scale}x: {bounds:?}", cell.letter);
                let [moved, missing] = controls.each_ref().map(ink);
                assert!(
                    moved.is_some() && !centred(moved),
                    "{} at {scale}x, moved: {moved:?}",
                    cell.letter
                );
                assert!(
                    missing.is_none(),
                    "{} at {scale}x, missing: {missing:?}",
                    cell.letter
                );
            }
        }
    }
}
