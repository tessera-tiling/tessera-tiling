// SPDX-License-Identifier: GPL-3.0-or-later
//! The cells of an area's thumbnail and the frame of the spacing picture, from `DrawnValues`.

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::AreaInitials;
use tessera_ui::preview::{
    CellKind, screen_frame_height, screen_picture, thumbnail_cells, thumbnail_hidden,
};
use tessera_ui::toolkit::drawn::DrawnValues;

const VALUES: DrawnValues = DrawnValues::DEFAULT;

fn initials(tiled: &[&str], floating: &[&str]) -> AreaInitials {
    AreaInitials {
        tiled: tiled.iter().map(|s| (*s).into()).collect(),
        floating: floating.iter().map(|s| (*s).into()).collect(),
    }
}

#[test]
fn thumbnail_cells_preserve_window_id_with_duplicate_initials() {
    use tessera_core::layout::WindowId;
    let mut source = initials(&["A", "A"], &["A"]);
    source.tiled[0].window = Some(WindowId::new(10));
    source.tiled[1].window = Some(WindowId::new(11));
    source.floating[0].window = Some(WindowId::new(12));
    let cells = thumbnail_cells(LayoutId::Tall, &source, &VALUES);
    assert_eq!(
        cells.iter().map(|cell| cell.window).collect::<Vec<_>>(),
        [
            Some(WindowId::new(10)),
            Some(WindowId::new(11)),
            Some(WindowId::new(12))
        ]
    );
}

#[test]
fn thumbnail_cells_stack_floating_windows_from_the_lower_right() {
    let cells = thumbnail_cells(
        LayoutId::Tall,
        &initials(&["A", "B"], &["C", "D", "E", "F"]),
        &VALUES,
    );
    let kinds: Vec<_> = cells.iter().map(|cell| cell.kind).collect();
    assert_eq!(
        kinds,
        [
            CellKind::Main,
            CellKind::Tiled,
            CellKind::Floating,
            CellKind::Floating,
            CellKind::Floating,
        ],
        "the arranged windows come first and a fourth floating window adds no cell"
    );
    let letters: Vec<_> = cells.iter().map(|cell| cell.letter.as_str()).collect();
    assert_eq!(letters, ["A", "B", "C", "D", "E"]);
    let area = VALUES.preview.area;
    let scene_width = f64::from(area.width());
    let scene_height = f64::from(area.height());
    let thumbnail = VALUES.thumbnail;
    for (index, cell) in cells[2..].iter().enumerate() {
        let step = index as f64;
        let rect = cell.rect;
        assert!(
            (rect.x
                - scene_width * (thumbnail.floating_start.0 - step * thumbnail.floating_step.0))
                .abs()
                < 1e-9,
            "x of {index}"
        );
        assert!(
            (rect.y
                - scene_height * (thumbnail.floating_start.1 - step * thumbnail.floating_step.1))
                .abs()
                < 1e-9,
            "y of {index}"
        );
        assert!(
            (rect.width - scene_width * thumbnail.floating_size.0).abs() < 1e-9,
            "width of {index}"
        );
        assert!(
            (rect.height - scene_height * thumbnail.floating_size.1).abs() < 1e-9,
            "height of {index}"
        );
    }
}

#[test]
fn a_thumbnail_counts_the_windows_under_another_as_hidden() {
    let four = initials(&["A", "B", "C", "D"], &[]);
    assert_eq!(
        thumbnail_cells(LayoutId::Maximized, &four, &VALUES).len(),
        1
    );
    assert_eq!(thumbnail_hidden(LayoutId::Maximized, &four, &VALUES), 3);
    assert_eq!(thumbnail_hidden(LayoutId::Tall, &four, &VALUES), 0);
}

#[test]
fn the_screen_frame_height_adds_the_panel_strip_only_when_it_shows() {
    let screen = VALUES.screen;
    let strip = (screen.bar + screen.bar_gap) as i32;
    assert_eq!(
        screen_frame_height(screen.width, false, &VALUES),
        screen.height
    );
    assert_eq!(
        screen_frame_height(screen.width, true, &VALUES),
        screen.height + strip
    );
    let half_width = screen.width / 2;
    assert_eq!(
        screen_frame_height(half_width, true, &VALUES),
        half_width * (screen.height + strip) / screen.width
    );
}

#[test]
fn screen_picture_keeps_the_scene_proportion() {
    let area = VALUES.preview.area;
    let (scene_width, scene_height) = (f64::from(area.width()), f64::from(area.height()));
    let screen = VALUES.screen;
    let frame_width = scene_width + 2.0 * screen.padding;
    let frame_height = scene_height + 2.0 * screen.padding;
    let picture = screen_picture(frame_width, frame_height, false, &VALUES).unwrap();
    assert_eq!(picture, (screen.padding, screen.padding, 1.0));

    let panel_height = frame_height + screen.bar + screen.bar_gap;
    assert_eq!(
        screen_picture(frame_width, panel_height, true, &VALUES),
        Some((
            screen.padding,
            screen.padding + screen.bar + screen.bar_gap,
            1.0
        ))
    );

    let wide_width = 3.0 * scene_width + 2.0 * screen.padding;
    let wide_height = 2.0 * scene_height + 2.0 * screen.padding;
    let (left, top, scale) = screen_picture(wide_width, wide_height, false, &VALUES).unwrap();
    assert_eq!(scale, 2.0);
    assert_eq!(
        (
            left + scene_width * scale / 2.0,
            top + scene_height * scale / 2.0
        ),
        (wide_width / 2.0, wide_height / 2.0)
    );

    let tall_width = 2.0 * scene_width + 2.0 * screen.padding;
    let tall_height = 3.0 * scene_height + 2.0 * screen.padding;
    let (left, top, scale) = screen_picture(tall_width, tall_height, false, &VALUES).unwrap();
    assert_eq!(scale, 2.0);
    assert_eq!(
        (
            left + scene_width * scale / 2.0,
            top + scene_height * scale / 2.0
        ),
        (tall_width / 2.0, tall_height / 2.0)
    );
}

#[test]
fn screen_picture_is_none_when_the_frame_leaves_no_room() {
    let screen = VALUES.screen;
    let area = VALUES.preview.area;
    let (scene_width, scene_height) = (f64::from(area.width()), f64::from(area.height()));
    assert_eq!(
        screen_picture(2.0 * screen.padding, screen.height as f64, false, &VALUES),
        None
    );
    assert_eq!(
        screen_picture(screen.width as f64, 2.0 * screen.padding, false, &VALUES),
        None
    );
    assert!(
        screen_picture(
            screen.width as f64,
            2.0 * screen.padding + scene_height,
            false,
            &VALUES
        )
        .is_some()
    );
    assert_eq!(
        screen_picture(
            2.0 * screen.padding + scene_width,
            2.0 * screen.padding + screen.bar + screen.bar_gap,
            true,
            &VALUES
        ),
        None
    );
}
