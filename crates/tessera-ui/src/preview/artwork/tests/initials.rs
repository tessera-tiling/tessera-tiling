// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preview::{CellKind, ThumbnailCell, thumbnail_plan};
use tessera_ui_test_support::assert_eq;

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
        for scale in [1, 2] {
            let image = frame.raster(160 * scale, 100 * scale).unwrap();
            for (label, cell) in labels.iter().zip(&cells) {
                assert_eq!(label.weight, drawn.thumbnail.letter_weight.css());
                let rect = cell.rect;
                let cx = (rect.x + rect.width / 2.) * f64::from(scale);
                let cy = (rect.y + rect.height / 2.) * f64::from(scale);
                let radius = label.size * f64::from(scale) * 0.6;
                let mut bounds = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
                for y in (cy - radius) as usize..(cy + radius) as usize {
                    for x in (cx - radius) as usize..(cx + radius) as usize {
                        let dx = x as f64 + 0.5 - cx;
                        let dy = y as f64 + 0.5 - cy;
                        let red = image.rgba[4 * (y * image.width + x)];
                        if dx * dx + dy * dy <= radius * radius
                            && red.abs_diff(label.color.0) < red.abs_diff(palette.canvas.0)
                        {
                            bounds[0] = bounds[0].min(dx);
                            bounds[1] = bounds[1].max(dx);
                            bounds[2] = bounds[2].min(dy);
                            bounds[3] = bounds[3].max(dy);
                        }
                    }
                }
                let [left, right, top, bottom] = bounds;
                assert!(
                    left < right
                        && top < bottom
                        && (left + right).abs() <= 2.
                        && (top + bottom).abs() <= 2.,
                    "{} at {scale}x: {bounds:?}",
                    cell.letter
                );
            }
        }
    }
}
