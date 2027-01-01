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

fn resolved_layout(layout: LayoutId) -> tessera_ui::toolkit::factory::ResolvedNode {
    use tessera_ui::toolkit::{
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    let node = tessera_ui::preferences::pages::previews::layout_preview(
        &NodeId::root(Surface::Preferences),
        "test",
        layout,
        &DRAWN,
    );
    ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 200,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        std::rc::Rc::new(DRAWN),
    )
}

#[test]
fn artwork_first_draw_does_not_rasterize() {
    use gtk4::prelude::*;
    gtk4::test_synced(|| {
        gtk4::init().unwrap();
        let picture = super::super::picture::Picture::new(gtk4::DrawingArea::new());
        let window = gtk4::Window::new();
        window.set_default_size(WIDTH, HEIGHT);
        window.set_child(Some(&picture.area));
        window.present();
        while gtk4::glib::MainContext::default().iteration(false) {}
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        super::super::cache::TEST_GATE
            .with_borrow_mut(|gate| *gate = Some((started_tx, release_rx)));
        picture.update(&resolved_layout(LayoutId::Tall));
        let pixels = render(|cr| {
            super::super::picture::paint(&picture.held.borrow(), &picture.area, cr, 320.0, 200.0)
        });
        assert!(
            pixels.data.iter().all(|byte| *byte == 0),
            "the first draw must not synchronously rasterize"
        );
        started_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("background preparation starts");
        release_tx.send(()).unwrap();
        window.set_child(None::<&gtk4::Widget>);
        window.destroy();
    });
}

#[test]
fn artwork_replaced_node_never_delivers_old_pixels() {
    use gtk4::prelude::*;
    gtk4::test_synced(|| {
        gtk4::init().unwrap();
        let picture = super::super::picture::Picture::new(gtk4::DrawingArea::new());
        let window = gtk4::Window::new();
        window.set_default_size(WIDTH, HEIGHT);
        window.set_child(Some(&picture.area));
        window.present();
        while gtk4::glib::MainContext::default().iteration(false) {}
        picture.held.borrow_mut().animations = false;
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        super::super::cache::TEST_GATE
            .with_borrow_mut(|gate| *gate = Some((started_tx, release_rx)));
        picture.update(&resolved_layout(LayoutId::Tall));
        let _ = render(|cr| {
            super::super::picture::paint(&picture.held.borrow(), &picture.area, cr, 320.0, 200.0)
        });
        started_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("old preparation runs");
        let replacement = resolved_layout(LayoutId::Grid);
        picture.update(&replacement);
        let _ = render(|cr| {
            super::super::picture::paint(&picture.held.borrow(), &picture.area, cr, 320.0, 200.0)
        });
        release_tx.send(()).unwrap();
        let dark = crate::preferences::style::is_dark(&picture.area);
        let scale = picture.area.scale_factor().max(1) as u32;
        let frame = replacement
            .preview
            .unwrap()
            .artwork(&DRAWN, dark, false, 320.0, 200.0, Playback::Still)
            .unwrap()
            .paint(320 * scale, 200 * scale)
            .unwrap();
        let expected = render(|cr| draw_artwork(cr, &frame, 320.0, 200.0));
        assert!(
            tessera_ui_linux_test_support::gtk::wait_until_within(
                std::time::Duration::from_secs(15),
                || {
                    let actual = render(|cr| {
                        super::super::picture::paint(
                            &picture.held.borrow(),
                            &picture.area,
                            cr,
                            320.0,
                            200.0,
                        )
                    });
                    picture.held.borrow().has_prepared_frame() && actual.data == expected.data
                },
            ),
            "old picture replaced the new picture"
        );
        window.set_child(None::<&gtk4::Widget>);
        window.destroy();
    });
}

fn render_picture(
    picture: &super::super::picture::Picture,
    ready: impl Fn(&Pixels) -> bool,
) -> Pixels {
    use gtk4::prelude::*;
    picture.held.borrow_mut().animations = false;
    let window = gtk4::Window::new();
    window.set_default_size(WIDTH, HEIGHT);
    window.set_child(Some(&picture.area));
    window.present();
    let _ = render(|cr| {
        super::super::picture::paint(&picture.held.borrow(), &picture.area, cr, 320., 200.)
    });
    let mut result = None;
    assert!(
        tessera_ui_linux_test_support::gtk::wait_until_within(
            std::time::Duration::from_secs(15),
            || {
                let pixels = render(|cr| {
                    super::super::picture::paint(
                        &picture.held.borrow(),
                        &picture.area,
                        cr,
                        320.,
                        200.,
                    )
                });
                let done = picture.held.borrow().has_prepared_frame() && ready(&pixels);
                if done {
                    result = Some(pixels);
                }
                done
            },
        ),
        "picture preparation timed out"
    );
    window.set_child(None::<&gtk4::Widget>);
    window.destroy();
    result.expect("prepared picture")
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

#[test]
fn artwork_gtk_real_welcome_uses_neutral_approved_picture() {
    use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
    use tessera_ui::toolkit::{
        component::TreeNode,
        factory::{Position, ResolvedNode},
        id::NodeId,
        layout::Rect,
    };
    gtk4::init().unwrap();
    let locale = tessera_i18n::Localizer::with_locale("en");
    let mut model = tessera_ui::preferences::PreferencesModel::new(&locale);
    model.welcome = Some(tessera_ui::preferences::Welcome {
        can_arrange: true,
        start_at_login: Some(true),
        needs_permission: false,
    });
    let tree = tessera_ui::preferences::pages::welcome::tree(&model).unwrap();
    let id = tessera_ui::preferences::pages::welcome::id()
        .child("picture")
        .child("after")
        .child("preview");
    fn find<'a>(node: &'a TreeNode, id: &NodeId) -> Option<&'a TreeNode> {
        if &node.id == id {
            Some(node)
        } else {
            node.children.iter().find_map(|c| find(c, id))
        }
    }
    let node = find(&tree, &id).unwrap();
    let resolved = ResolvedNode::of(
        node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 200,
        }),
        &locale,
        std::rc::Rc::new(DRAWN),
    );
    let picture = super::super::picture::Picture::new(gtk4::DrawingArea::new());
    let dark = crate::preferences::style::is_dark(&picture.area);
    picture.update(&resolved);
    picture.held.borrow_mut().animations = false;
    let expected = Artwork::Diagram(Diagram::Welcome)
        .frame(
            dark,
            Some(palette_for_scheme(&DRAWN, dark)),
            None,
            Playback::Still,
        )
        .unwrap()
        .raster(320, 200)
        .unwrap();
    let actual = render_picture(&picture, |_| true);
    let mut wrong = 0;
    for y in 0..200usize {
        for x in 0..320usize {
            let p = expected.rgba.as_chunks::<4>().0[y * 320 + x];
            let premul = |c: u8| ((u16::from(c) * u16::from(p[3]) + 127) / 255) as u8;
            if !near(
                actual.at(x as f64, y as f64),
                [premul(p[0]), premul(p[1]), premul(p[2]), p[3]],
            ) {
                wrong += 1;
            }
        }
    }
    assert!(wrong < 1600, "{wrong} differing pixels");
}

#[test]
fn artwork_gtk_mouse_diagram_matches_the_approved_drawing() {
    use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
    use tessera_ui::toolkit::{
        component::{NodeKind, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    gtk4::init().unwrap();
    let geometry = tessera_ui::preferences::diagram::RowDiagram::PointerFollowsFocus.geometry();
    let node =
        TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram).with_diagram(geometry);
    let locale = tessera_i18n::Localizer::with_locale("en");
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 200,
        }),
        &locale,
        std::rc::Rc::new(DRAWN),
    );
    let picture = super::super::picture::Picture::new(gtk4::DrawingArea::new());
    let dark = crate::preferences::style::is_dark(&picture.area);
    picture.update(&resolved);
    let frame = Artwork::Diagram(Diagram::Warp)
        .frame(
            dark,
            Some(palette_for_scheme(&DRAWN, dark)),
            None,
            Playback::Still,
        )
        .unwrap()
        .raster(320, 200)
        .unwrap();
    let actual = render_picture(&picture, |_| true);
    let mut wrong = 0;
    for y in 0..200usize {
        for x in 0..320usize {
            let p = frame.rgba.as_chunks::<4>().0[y * 320 + x];
            let premul = |c: u8| ((u16::from(c) * u16::from(p[3]) + 127) / 255) as u8;
            if !near(
                actual.at(x as f64, y as f64),
                [premul(p[0]), premul(p[1]), premul(p[2]), p[3]],
            ) {
                wrong += 1;
            }
        }
    }
    assert!(wrong < 320, "{dark}: {wrong} mismatched pixels");
}

#[test]
fn framed_preview_has_its_final_height_before_its_first_allocation() {
    use gtk4::prelude::*;
    use tessera_ui::toolkit::{
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    gtk4::init().unwrap();
    let locale = tessera_i18n::Localizer::with_locale("en");
    let node = tessera_ui::preferences::pages::previews::layout_preview(
        &NodeId::root(Surface::Preferences),
        "test",
        tessera_core::layout::LayoutId::Tall,
        &DRAWN,
    );
    let aspect = node.preview.as_ref().expect("a framed preview").aspect;
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 315,
            height: 200,
        }),
        &locale,
        std::rc::Rc::new(DRAWN),
    );
    let picture = super::super::picture::Picture::new(gtk4::DrawingArea::new());
    // The peer asks for the drawn preview height before it hands the node to the picture.
    picture.area.set_content_height(100);
    picture.update(&resolved);
    for width in [315, 500] {
        assert_eq!(
            picture.area.measure(gtk4::Orientation::Vertical, width).1,
            (f64::from(width) * aspect).round() as i32,
            "height at width {width}"
        );
    }
    // A row that measures without a width must not squeeze a capped picture to its siblings.
    let cap = node
        .preview
        .as_ref()
        .and_then(|frame| frame.cap_width)
        .expect("a capped preview");
    assert_eq!(
        picture.area.measure(gtk4::Orientation::Vertical, -1).1,
        (cap * aspect).round() as i32,
        "height without a width"
    );
}

#[test]
fn artwork_gtk_peer_repaints_when_layout_changes() {
    use tessera_ui::toolkit::{
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
    };
    gtk4::init().unwrap();
    let locale = tessera_i18n::Localizer::with_locale("en");
    let area = gtk4::DrawingArea::new();
    let picture = super::super::picture::Picture::new(area);
    let dark = crate::preferences::style::is_dark(&picture.area);
    let node = |layout| {
        tessera_ui::preferences::pages::previews::layout_preview(
            &NodeId::root(Surface::Preferences),
            "test",
            layout,
            &DRAWN,
        )
    };
    let pixels = |layout| {
        let node = node(layout);
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 320,
                height: 200,
            }),
            &locale,
            std::rc::Rc::new(DRAWN),
        );
        picture.update(&resolved);
        let frame = node.preview.unwrap();
        let expected = frame
            .artwork(
                &DRAWN,
                dark,
                false,
                320.,
                200.,
                tessera_ui::preview::artwork::Playback::Still,
            )
            .unwrap()
            .raster(320, 200)
            .unwrap();
        let actual = render_picture(&picture, |actual| {
            [(30, 45), (30, 125), (210, 55), (210, 155)]
                .into_iter()
                .all(|(x, y)| {
                    let pixel = expected.rgba.as_chunks::<4>().0[y * 320 + x];
                    let premul = |c: u8| ((u16::from(c) * u16::from(pixel[3]) + 127) / 255) as u8;
                    near(
                        actual.at(x as f64, y as f64),
                        [
                            premul(pixel[0]),
                            premul(pixel[1]),
                            premul(pixel[2]),
                            pixel[3],
                        ],
                    )
                })
        });
        for (x, y) in [(30, 45), (30, 125), (210, 55), (210, 155)] {
            let a = actual.at(x as f64, y as f64);
            let p = expected.rgba.as_chunks::<4>().0[y * 320 + x];
            let premul = |c: u8| ((u16::from(c) * u16::from(p[3]) + 127) / 255) as u8;
            assert!(
                near(a, [premul(p[0]), premul(p[1]), premul(p[2]), p[3]]),
                "{layout:?} {x},{y}: {a:?} {p:?}"
            );
        }
        actual.data
    };
    assert_ne!(pixels(LayoutId::Tall), pixels(LayoutId::Grid));
}

#[test]
fn artwork_gtk_live_miniature_keeps_neutral_landscape() {
    let cells = thumbnail_cells(LayoutId::Tall, &initials(&["", "", ""], &[]), &DRAWN);
    for dark in [false, true] {
        let palette = palette_for_scheme(&DRAWN, dark);
        let expected = thumbnail_plan(&cells, 0, &DRAWN, 320., 200., None)
            .unwrap()
            .artwork(palette)
            .paint(320, 200)
            .unwrap();
        let actual = render(|cr| {
            draw_thumbnail(
                cr,
                ThumbnailPaint {
                    width: 320.,
                    height: 200.,
                    drawn: &DRAWN,
                    dark,
                    cells: &cells,
                    hidden: 0,
                    picture_aspect: None,
                },
            )
        });
        for (x, y) in [(30, 45), (30, 125), (210, 55), (210, 155)] {
            let a = actual.at(x as f64, y as f64);
            let p = expected.pixels.rgba.as_chunks::<4>().0[y * 320 + x];
            let premul = |c: u8| ((u16::from(c) * u16::from(p[3]) + 127) / 255) as u8;
            assert!(
                near(a, [premul(p[0]), premul(p[1]), premul(p[2]), p[3]]),
                "{dark} {x},{y}: {a:?} {p:?}"
            );
        }
    }
}

#[test]
fn artwork_gtk_preview_matches_neutral_pixels() {
    use tessera_ui::preview::artwork::Playback;
    let frame = PreviewFrame {
        layout: Some(LayoutId::Tall),
        aspect: 0.625,
        cap_width: Some(160.),
        spacing: None,
        layout_spacing: None,
        windows: None,
        options: None,
    };
    for dark in [false, true] {
        let reference = frame
            .artwork(&DRAWN, dark, false, 320., 200., Playback::Still)
            .unwrap()
            .raster(320, 200)
            .unwrap();
        let actual = render(|cr| {
            draw_preview(
                cr,
                PreviewPaint {
                    size: (320., 200.),
                    drawn: &DRAWN,
                    dark,
                    frame: &frame,
                    time_ms: 0,
                },
            )
        });
        let mut mismatch = 0;
        for y in 0..200usize {
            for x in 0..320usize {
                let a = actual.at(x as f64, y as f64);
                let p = reference.rgba.as_chunks::<4>().0[y * 320 + x];
                let premul = |c: u8| ((u16::from(c) * u16::from(p[3]) + 127) / 255) as u8;
                let b = [premul(p[0]), premul(p[1]), premul(p[2]), p[3]];
                if !near(a, b) {
                    mismatch += 1;
                }
            }
        }
        assert!(mismatch < 320, "{dark}: {mismatch} differing pixels");
    }
}

fn initials(tiled: &[&str], floating: &[&str]) -> AreaInitials {
    AreaInitials {
        tiled: tiled.iter().map(|s| (*s).into()).collect(),
        floating: floating.iter().map(|s| (*s).into()).collect(),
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
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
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
        let mut frames = Vec::new();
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
            let expected = frame
                .artwork(
                    &drawn,
                    true,
                    high,
                    320.,
                    200.,
                    tessera_ui::preview::artwork::Playback::At(0),
                )
                .and_then(|frame| frame.raster(320, 200))
                .expect("neutral spacing artwork");
            let at = ((y as usize * 320) + (x + 1.) as usize) * 4;
            let p = &expected.rgba[at..at + 4];
            let rgb =
                [p[0], p[1], p[2]].map(|v| ((u16::from(v) * u16::from(p[3]) + 127) / 255) as u8);
            assert!(
                near(pixels.at(x + 1., y), [rgb[0], rgb[1], rgb[2], p[3]]),
                "high contrast={high}: pixel at ({}, {y}) painted {:?}, neutral {:?}",
                x + 1.,
                pixels.at(x + 1., y),
                p
            );
            frames.push(expected.rgba);
            if high {
                let rgb = |PreviewColor(r, g, b)| [r, g, b].map(f64::from);
                assert!(
                    tessera_ui::wcag::contrast_ratio(rgb(stroke), rgb(palette.window.fill)) >= 3.
                );
            }
        }
        assert_ne!(
            frames[0], frames[1],
            "high contrast changes the neutral artwork"
        );
    });
}
