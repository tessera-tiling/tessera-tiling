// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout thumbnail raster: the tile and the windows of the layout, in the accent colour.

use tessera_core::layout::LayoutId;
use tessera_ui::thumbnail::{Thumbnail, layout_thumbnail};
use tessera_ui::toolkit::drawn::DrawnValues;

const TILE: [u8; 4] = {
    let canvas = DrawnValues::DEFAULT.dark.preview.canvas;
    [canvas.0, canvas.1, canvas.2, 0x33]
};

const ACCENT: [u8; 4] = {
    let accent = DrawnValues::DEFAULT.dark.preview.accent.fill;
    [accent.0, accent.1, accent.2, 0xff]
};

fn tall() -> Thumbnail {
    layout_thumbnail(LayoutId::Tall, &DrawnValues::DEFAULT).expect("the engine arranges Tall")
}

fn rows(thumbnail: &Thumbnail) -> Vec<Vec<[u8; 4]>> {
    thumbnail
        .rgba
        .chunks(4 * thumbnail.width)
        .map(|row| row.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect())
        .collect()
}

#[test]
fn the_raster_is_a_30_by_19_tile_over_a_translucent_grey() {
    let thumbnail = tall();
    assert_eq!((thumbnail.width, thumbnail.height), (30, 19));
    assert_eq!(thumbnail.rgba.len(), 30 * 19 * 4);
    assert!(
        rows(&thumbnail)
            .iter()
            .flatten()
            .all(|p| *p == TILE || *p == ACCENT),
        "the tile has the background and the accent colour only"
    );
}

#[test]
fn the_raster_width_is_the_menu_thumbnail_width() {
    let mut wider = DrawnValues::DEFAULT;
    wider.menu.thumbnail_width = 40.0;
    let thumbnail = layout_thumbnail(LayoutId::Tall, &wider).unwrap();
    assert_eq!((thumbnail.width, thumbnail.height), (40, 25));
    assert_eq!(thumbnail.rgba.len(), 40 * 25 * 4);
}

#[test]
fn the_raster_follows_the_logical_area_it_was_given() {
    let taller = DrawnValues {
        tray_thumbnail: tessera_core::geometry::Rect::new(0, 0, 160, 160).expect("a valid area"),
        ..DrawnValues::DEFAULT
    };
    let thumbnail = layout_thumbnail(LayoutId::Tall, &taller).unwrap();
    assert_eq!((thumbnail.width, thumbnail.height), (30, 30));
}

#[test]
fn only_the_main_window_is_filled_the_others_keep_an_outline() {
    let rows = rows(&tall());
    let accent = |x: usize, y: usize| rows[y][x] == ACCENT;
    // A 3x3 block of accent pixels exists only inside a filled window.
    let filled = (0..rows.len() - 2).any(|y| {
        (0..rows[0].len() - 2).any(|x| (0..3).all(|dy| (0..3).all(|dx| accent(x + dx, y + dy))))
    });
    assert!(filled, "the main window is filled");
    // Background between two accent pixels of a row, 3 or more wide, is the
    // inside of an outline: a gap between windows is 1 pixel.
    let hollow = rows.iter().any(|row| {
        let mut open = false;
        let mut run = 0;
        for p in row {
            if *p == TILE {
                run += 1;
                continue;
            }
            if open && run >= 3 {
                return true;
            }
            open = true;
            run = 0;
        }
        false
    });
    assert!(
        hollow,
        "an other window is an outline round the tile background"
    );
}
