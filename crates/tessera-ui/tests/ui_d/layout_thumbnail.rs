// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout thumbnail raster: the tile and the windows of the layout, in the accent colour.

use tessera_core::layout::LayoutId;
use tessera_ui::thumbnail::{Thumbnail, layout_thumbnail};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::assert_eq;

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
fn artwork_palette_menu_keeps_the_landscape_and_translucent_gaps() {
    let thumbnail = tall();
    assert_eq!((thumbnail.width, thumbnail.height), (30, 19));
    assert_eq!(thumbnail.rgba.len(), 30 * 19 * 4);
    let rows = rows(&thumbnail);
    let menu = DrawnValues::DEFAULT.menu;
    assert_eq!(
        rows[0][0],
        [
            menu.backdrop.0,
            menu.backdrop.1,
            menu.backdrop.2,
            (menu.backdrop_alpha * 255.).round() as u8
        ]
    );
    let mut shades = std::collections::BTreeSet::new();
    for row in &rows {
        for pixel in &row[..12] {
            if pixel[3] == 255 {
                shades.insert(*pixel);
            }
        }
    }
    assert!(
        shades.len() > 8,
        "the landscape must not collapse to a solid tile"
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
fn artwork_scene_every_menu_layout_has_a_complete_still() {
    for layout in LayoutId::ALL {
        let image = layout_thumbnail(layout, &DrawnValues::DEFAULT).unwrap();
        assert!(
            image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 255),
            "{layout:?}"
        );
    }
}

#[test]
fn artwork_palette_menu_reacts_to_a_live_accent() {
    let mut drawn = DrawnValues::DEFAULT;
    drawn.dark.preview = drawn
        .dark
        .preview
        .with_accent(tessera_ui::preview::PreviewColor(224, 42, 88));
    let tinted = layout_thumbnail(LayoutId::Tall, &drawn).unwrap();
    assert!(
        tinted
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| p[0] > p[2] && p[3] == 255)
    );
}
