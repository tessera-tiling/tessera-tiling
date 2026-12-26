// SPDX-License-Identifier: GPL-3.0-or-later
//! What the layout pictures paint, measured on a rendered surface: the colors of the main
//! window and the others in both themes, the border and corner of a window, the line under
//! the title bar and the "+N" badge of a maximized thumbnail.

use super::*;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::{AreaInitials, Margins};
use tessera_ui::preview::{
    CellKind, PicturePlan, PreviewColor, PreviewPalette, screen_frame_height, screen_picture,
    spacing_plan, thumbnail_cells, thumbnail_hidden,
};
use tessera_ui::toolkit::component::{PreviewFrame, PreviewSpacing};

/// The values the painters read; the screen area is the core's.
const DRAWN: DrawnValues = DrawnValues::DEFAULT;
const PALETTE_DARK: PreviewPalette = DRAWN.dark.preview;
const PALETTE_LIGHT: PreviewPalette = DRAWN.light.preview;
const LOGICAL_WIDTH: f64 = DRAWN.preview.area.width() as f64;
const LOGICAL_HEIGHT: f64 = DRAWN.preview.area.height() as f64;

/// The surface a picture is drawn on: 2 device pixels per logical unit of the 160 x 100 scene.
const SCALE: f64 = 2.0;
const WIDTH: i32 = 320;
const HEIGHT: i32 = 200;

struct Pixels {
    data: Vec<u8>,
    stride: usize,
}

impl Pixels {
    /// The premultiplied color at device pixel (`x`, `y`) as `[r, g, b, a]`.
    fn at(&self, x: f64, y: f64) -> [u8; 4] {
        let offset = y as usize * self.stride + x as usize * 4;
        // Cairo's ARGB32 is little-endian BGRA in memory.
        [
            self.data[offset + 2],
            self.data[offset + 1],
            self.data[offset],
            self.data[offset + 3],
        ]
    }
}

fn render(draw: impl FnOnce(&cairo::Context)) -> Pixels {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, WIDTH, HEIGHT).unwrap();
    let cr = cairo::Context::new(&surface).unwrap();
    draw(&cr);
    drop(cr);
    let stride = surface.stride() as usize;
    Pixels {
        data: surface.take_data().unwrap().to_vec(),
        stride,
    }
}

fn opaque(color: PreviewColor) -> [u8; 4] {
    [color.0, color.1, color.2, 255]
}

fn near(actual: [u8; 4], expected: [u8; 4]) -> bool {
    actual.iter().zip(expected).all(|(a, e)| a.abs_diff(e) <= 1)
}

fn themes() -> [(bool, &'static PreviewPalette); 2] {
    [(true, &PALETTE_DARK), (false, &PALETTE_LIGHT)]
}

fn initials(tiled: &[&str], floating: &[&str]) -> AreaInitials {
    AreaInitials {
        tiled: tiled.iter().map(|s| (*s).to_owned()).collect(),
        floating: floating.iter().map(|s| (*s).to_owned()).collect(),
    }
}

fn thumbnail(dark: bool, layout: LayoutId, initials: &AreaInitials) -> Pixels {
    let cells = thumbnail_cells(layout, initials, &DRAWN);
    let hidden = thumbnail_hidden(layout, initials, &DRAWN);
    let palette = palette_for_scheme(&DRAWN, dark);
    render(|cr| {
        let (red, green, blue) = palette.canvas.unit();
        cr.set_source_rgb(red, green, blue);
        cr.paint().unwrap();
        draw_thumbnail(
            cr,
            ThumbnailPaint {
                width: f64::from(WIDTH),
                height: f64::from(HEIGHT),
                drawn: &DRAWN,
                dark,
                cells: &cells,
                hidden,
                picture_aspect: None,
            },
        )
    })
}

#[test]
fn the_main_cell_is_brand_and_the_others_brand_soft_in_both_themes() {
    let initials = initials(&["F", "M", "T"], &[]);
    let cells = thumbnail_cells(LayoutId::Tall, &initials, &DRAWN);
    for (dark, palette) in themes() {
        let pixels = thumbnail(dark, LayoutId::Tall, &initials);
        for cell in &cells {
            // Inside the border and clear of the letter in the middle.
            let (x, y) = ((cell.rect.x + 4.0) * SCALE, (cell.rect.y + 4.0) * SCALE);
            let expected = match cell.kind {
                CellKind::Main => palette.accent.fill,
                _ => palette.window.fill,
            };
            assert!(
                near(pixels.at(x, y), opaque(expected)),
                "{:?} cell at {x},{y}: {:?}",
                cell.kind,
                pixels.at(x, y)
            );
        }
    }
}

#[test]
fn a_cell_has_a_one_and_a_half_pixel_border_and_a_four_pixel_corner() {
    let initials = initials(&["F", "M"], &[]);
    let cell = thumbnail_cells(LayoutId::Tall, &initials, &DRAWN)[1].clone();
    for (dark, palette) in themes() {
        let pixels = thumbnail(dark, LayoutId::Tall, &initials);
        let (x, y) = (
            cell.rect.x * SCALE,
            (cell.rect.y + cell.rect.height / 2.0) * SCALE,
        );
        // The border is inside the cell's box: 1.5 px of brand from its edge, then the fill.
        assert!(near(pixels.at(x + 0.5, y), opaque(palette.window.stroke)));
        assert!(near(pixels.at(x + 3.0, y), opaque(palette.window.fill)));
        // A 4 px corner leaves the very corner of the box unpainted by the cell: only the
        // screen canvas shows there.
        let corner = pixels.at(x.floor(), (cell.rect.y * SCALE).floor());
        assert!(
            !near(corner, opaque(palette.window.fill))
                && !near(corner, opaque(palette.window.stroke)),
            "the cell does not paint its corner: {corner:?}"
        );
    }
}

#[test]
fn a_maximized_thumbnail_draws_one_cell_and_a_badge_for_the_rest() {
    let initials = initials(&["A", "B", "C", "D"], &[]);
    assert_eq!(
        thumbnail_cells(LayoutId::Maximized, &initials, &DRAWN).len(),
        1
    );
    assert_eq!(thumbnail_hidden(LayoutId::Maximized, &initials, &DRAWN), 3);
    assert_eq!(thumbnail_hidden(LayoutId::Tall, &initials, &DRAWN), 0);
    let cells = thumbnail_cells(LayoutId::Maximized, &initials, &DRAWN);

    for (dark, palette) in themes() {
        let with = thumbnail(dark, LayoutId::Maximized, &initials);
        // The badge sits 5 px from the right and 4 px from the bottom of the picture, on the
        // card color; its padding is clear of the text.
        let badge = with.at(
            f64::from(WIDTH) - 5.0 * 1.0 - 2.0,
            f64::from(HEIGHT) - 4.0 - 7.0,
        );
        assert!(near(badge, opaque(palette.canvas)), "badge {badge:?}");
        // The pill and its text are the only difference from the same picture with no hidden
        // window.
        let without = render(|cr| {
            draw_thumbnail(
                cr,
                ThumbnailPaint {
                    width: f64::from(WIDTH),
                    height: f64::from(HEIGHT),
                    drawn: &DRAWN,
                    dark,
                    cells: &cells,
                    hidden: 0,
                    picture_aspect: None,
                },
            )
        });
        assert!(with.data != without.data, "the badge paints something");
    }
    // The screen has the card color too, so no pixel tells an absent badge from a pill: the
    // plan of the picture that hides no window carries none.
    let cells = thumbnail_cells(LayoutId::Tall, &initials, &DRAWN);
    let hidden = thumbnail_hidden(LayoutId::Tall, &initials, &DRAWN);
    let tall = thumbnail_plan(
        &cells,
        hidden,
        &DRAWN,
        f64::from(WIDTH),
        f64::from(HEIGHT),
        None,
    );
    assert_eq!(tall.unwrap().badge, None);
}

fn spacing_picture(palette: &PreviewPalette, layout: LayoutId) -> (Pixels, PicturePlan) {
    let spacing = PreviewSpacing {
        layout,
        gap: Some(8),
        margins: Margins {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
        menu_bar: false,
        ..PreviewSpacing::default()
    };
    let plan = spacing_plan(&spacing, &DRAWN, f64::from(WIDTH), f64::from(HEIGHT)).unwrap();
    let pixels = render(|cr| {
        draw_plan(
            cr,
            &DRAWN,
            palette,
            &plan,
            tessera_ui_tables::gtk::SYSTEM_FONT_FAMILY,
        )
    });
    (pixels, plan)
}

#[test]
fn a_spacing_window_has_a_two_pixel_border_a_seven_pixel_corner_and_a_title_line() {
    for (_, palette) in themes() {
        let (pixels, plan) = spacing_picture(palette, LayoutId::Tall);
        assert_eq!(plan.windows.len(), 3);
        for window in &plan.windows {
            let (fill, stroke) = (palette.color(window.fill), palette.color(window.stroke));
            let r = window.body.rect;
            let fit = plan.fit;
            let (x, y) = (fit.left + r.x * fit.scale, fit.top + r.y * fit.scale);
            let middle = y + r.height * fit.scale / 2.0;
            assert!(near(pixels.at(x + 1.0, middle), opaque(stroke)), "border");
            assert!(near(pixels.at(x + 5.0, middle), opaque(fill)), "fill");
            let corner = pixels.at(x.floor(), y.floor());
            assert_eq!(corner[3], 0, "a 7 px corner leaves {corner:?}");
            // The line under the title bar: 1.5 px at 11.5 px from the top, 45 % of the ink.
            let line = pixels.at(x + 10.0, y + 12.0);
            let body = pixels.at(x + 10.0, y + 20.0);
            assert!(near(body, opaque(fill)), "body {body:?}");
            assert!(!near(line, opaque(fill)), "title line {line:?}");
        }
    }
}

#[test]
fn the_spacing_picture_of_a_maximized_layout_has_one_window_and_a_badge() {
    let (pixels, plan) = spacing_picture(&PALETTE_LIGHT, LayoutId::Maximized);
    assert_eq!(plan.windows.len(), 1);
    // Three windows stand on one frame: the badge reads +2 at the lower right of the scene.
    assert_eq!(
        plan.badge.as_ref().map(|badge| badge.label.as_str()),
        Some("+2")
    );
    let fit = plan.fit;
    let badge = pixels.at(
        fit.left + LOGICAL_WIDTH * fit.scale - 5.0 - 2.0,
        fit.top + LOGICAL_HEIGHT * fit.scale - 4.0 - 7.0,
    );
    assert!(near(badge, opaque(PALETTE_LIGHT.canvas)), "badge {badge:?}");
}

/// The window the layout puts first, as the surface of `width` x `height` shows it once settled.
fn preview(dark: bool, width: i32, height: i32) -> (Pixels, f64, f64, f64) {
    let frame = PreviewFrame {
        layout: Some(LayoutId::Tall),
        aspect: LOGICAL_HEIGHT / LOGICAL_WIDTH,
        cap_width: None,
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    let initial = picture_plan(&frame, &DRAWN, f64::from(width), f64::from(height), 0).unwrap();
    let clock = initial.clock.expect("a layout picture has a clock");
    let time = clock.time_ms(true, 0);
    let plan = picture_plan(&frame, &DRAWN, f64::from(width), f64::from(height), time).unwrap();
    let first = plan.windows[0].body.rect;
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width, height).unwrap();
    let cr = cairo::Context::new(&surface).unwrap();
    draw_plan(
        &cr,
        &DRAWN,
        palette_for_scheme(&DRAWN, dark),
        &plan,
        tessera_ui_tables::gtk::SYSTEM_FONT_FAMILY,
    );
    drop(cr);
    let stride = surface.stride() as usize;
    let scale = plan.fit.scale;
    let pixels = Pixels {
        data: surface.take_data().unwrap().to_vec(),
        stride,
    };
    (
        pixels,
        plan.fit.left + first.x * scale,
        plan.fit.top + first.y * scale,
        scale,
    )
}

#[test]
fn the_title_line_shows_on_the_big_preview_and_not_on_a_row_picture() {
    for (dark, palette) in themes() {
        // The Layouts page's preview is wide; the picture on a row of the list is narrow.
        let (big, x, y, _) = preview(dark, 320, 200);
        let (small, sx, sy, _) = preview(dark, 80, 50);
        let fill = opaque(palette.accent.fill);
        assert!(near(big.at(x + 12.0, y + 20.0), fill), "big body");
        assert!(!near(big.at(x + 12.0, y + 12.0), fill), "big title line");
        // 1.5 px of border and no line: a few pixels in, the whole height is the fill.
        assert!(
            near(small.at(sx + 4.0, sy + 12.0), fill),
            "small {:?}",
            small.at(sx + 4.0, sy + 12.0)
        );
        assert!(near(small.at(sx + 4.0, sy + 20.0), fill));
    }
}

#[test]
fn the_panel_strip_grows_the_frame_and_keeps_the_picture_400_by_250() {
    assert_eq!(screen_frame_height(420, false, &DRAWN), 270);
    assert_eq!(screen_frame_height(420, true, &DRAWN), 285);
    assert_eq!(screen_frame_height(210, true, &DRAWN), 142);
    let (left, top, scale) = screen_picture(420.0, 285.0, true, &DRAWN).unwrap();
    assert_eq!((left, top, scale), (10.0, 25.0, 2.5));
    let (left, top, scale) = screen_picture(420.0, 270.0, false, &DRAWN).unwrap();
    assert_eq!((left, top, scale), (10.0, 10.0, 2.5));
}

#[test]
fn floating_thumbnail_cells_step_by_nine_and_eight_percent() {
    let initials = initials(&[], &["A", "B", "C"]);
    let cells = thumbnail_cells(LayoutId::Tall, &initials, &DRAWN);
    let floating: Vec<_> = cells
        .iter()
        .filter(|cell| cell.kind == CellKind::Floating)
        .collect();
    assert_eq!(floating.len(), 3);
    for (index, cell) in floating.iter().enumerate() {
        let step = index as f64;
        assert!((cell.rect.x - 160.0 * (0.58 - step * 0.09)).abs() < 1e-9);
        assert!((cell.rect.y - 100.0 * (0.46 - step * 0.08)).abs() < 1e-9);
    }
}

#[test]
fn a_dark_scheme_selects_the_dark_palette() {
    assert_eq!(palette_for_scheme(&DRAWN, true), &PALETTE_DARK);
    assert_eq!(palette_for_scheme(&DRAWN, false), &PALETTE_LIGHT);
}

/// No canvas is drawn behind the spacing windows: a point inside
/// the picture that no window covers stays transparent.
#[test]
fn spacing_scene_paints_no_canvas_behind_the_windows() {
    let spacing = PreviewSpacing {
        layout: LayoutId::Tall,
        gap: Some(8),
        margins: Margins {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
        menu_bar: false,
        ..PreviewSpacing::default()
    };
    // The frame leaves the screen a 10 px ring, so the scene sits at scale 1 at (10, 10).
    let (frame_width, frame_height) = (LOGICAL_WIDTH + 20.0, LOGICAL_HEIGHT + 20.0);
    let plan = spacing_plan(&spacing, &DRAWN, frame_width, frame_height)
        .expect("default spacing has windows");
    assert_eq!(plan.canvas, None);
    let fit = plan.fit;
    assert!((fit.scale - 1.0).abs() < 1e-9, "scale {}", fit.scale);
    let covered = |x: f64, y: f64| {
        plan.windows.iter().any(|w| {
            let r = w.body.rect;
            x >= r.x - DRAWN.picture.big.border
                && x <= r.x + r.width + DRAWN.picture.big.border
                && y >= r.y - DRAWN.picture.big.border
                && y <= r.y + r.height + DRAWN.picture.big.border
        })
    };
    let (x, y) = (1..LOGICAL_WIDTH as i32 - 1)
        .flat_map(|x| (8..LOGICAL_HEIGHT as i32 - 8).map(move |y| (x, y)))
        .map(|(x, y)| (f64::from(x) + 0.5, f64::from(y) + 0.5))
        .find(|&(x, y)| !covered(x, y))
        .expect("some point lies outside every window");
    let surface = cairo::ImageSurface::create(
        cairo::Format::ARgb32,
        frame_width as i32,
        frame_height as i32,
    )
    .unwrap();
    let cr = cairo::Context::new(&surface).unwrap();
    draw_plan(
        &cr,
        &DRAWN,
        &PALETTE_LIGHT,
        &plan,
        tessera_ui_tables::gtk::SYSTEM_FONT_FAMILY,
    );
    drop(cr);
    let stride = surface.stride() as usize;
    let data = surface.take_data().unwrap();
    let offset = (fit.top + y) as usize * stride + (fit.left + x) as usize * 4;
    assert_eq!(data[offset..offset + 4], [0, 0, 0, 0]);
}

#[test]
fn dark_mouse_strokes_are_legible_on_the_greybird_card() {
    use tessera_ui::preferences::diagram::RowDiagram;
    let drawn = DRAWN.with_accent(PreviewColor(30, 87, 148));
    for diagram in [
        RowDiagram::PointerFollowsFocus,
        RowDiagram::FocusFollowsPointer,
        RowDiagram::SwapOnDrag,
        RowDiagram::ResizeOnDrag,
    ] {
        let pixels = render(|cr| {
            super::super::draw_diagram(cr, 320., 200., &drawn, true, &diagram.geometry())
        });
        let pixel = pixels
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .find(|p| p[3] == 255)
            .unwrap();
        let rgb = [pixel[2], pixel[1], pixel[0]].map(f64::from);
        assert!(tessera_ui::wcag::contrast_ratio(rgb, [70., 72., 73.]) >= 3.);
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn high_contrast_spacing_outlines_use_ink() {
    gtk4::test_synced(|| {
        let frame = PreviewFrame {
            layout: Some(LayoutId::Tall),
            aspect: LOGICAL_HEIGHT / LOGICAL_WIDTH,
            cap_width: None,
            spacing: Some(PreviewSpacing {
                layout: LayoutId::Tall,
                ..PreviewSpacing::default()
            }),
            layout_spacing: None,
            windows: None,
            options: None,
        };
        let drawn = DRAWN.with_accent(PreviewColor(15, 59, 113));
        let plan = picture_plan(&frame, &drawn, 320., 200., 0).unwrap();
        let rect = plan.windows[1].body.rect;
        let x = plan.fit.left + rect.x * plan.fit.scale;
        let y = plan.fit.top + (rect.y + rect.height / 2.) * plan.fit.scale;
        for high in [false, true] {
            crate::preferences::style::set_provider_high_contrast(high);
            let pixels = render(|cr| {
                draw_preview(
                    cr,
                    PreviewPaint {
                        size: (320., 200.),
                        drawn: &drawn,
                        dark: true,
                        frame: &frame,
                        time_ms: 0,
                    },
                )
            });
            crate::preferences::style::set_provider_high_contrast(false);
            let palette = drawn.dark.preview;
            let stroke = if high {
                palette.ink
            } else {
                palette.window.stroke
            };
            assert!(near(pixels.at(x + 1., y), opaque(stroke)));
            if high {
                let rgb = |PreviewColor(r, g, b)| [r, g, b].map(f64::from);
                assert!(
                    tessera_ui::wcag::contrast_ratio(rgb(stroke), rgb(palette.window.fill)) >= 3.
                );
            }
        }
    });
}
