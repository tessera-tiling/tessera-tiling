// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the preferences window follow the values of the realization: the screen area
//! of a layout preview, the ring of the spacing frame, the number of windows of the spacing
//! picture, the shadow of a floating cell and the ink of a diagram are the core's
//! (`DrawnValues`), so a changed value changes the pixels and the library holds none of its own.
//!
//! the `all` live session runs `cargo test -p tessera-ui-gtk --test layout_preview_geometry`.

use crate::support;

use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preferences::pages::previews::{layout_preview, row_diagram, spacing_preview};
use tessera_ui::preview::{PreviewColor, PreviewRect};
use tessera_ui::toolkit::component::{
    Miniature, MiniaturePiece, NodeKind, PreviewSpacing, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

/// A picture of `width` x `height` device pixels read back as premultiplied `[r, g, b, a]`.
struct Pixels {
    data: Vec<u8>,
    stride: usize,
    dark: bool,
}

impl Pixels {
    fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let offset = y * self.stride + x * 4;
        // Cairo's ARGB32 is little-endian BGRA in memory.
        [
            self.data[offset + 2],
            self.data[offset + 1],
            self.data[offset],
            self.data[offset + 3],
        ]
    }
}

fn painted_picture(
    area: &gtk4::Widget,
    width: i32,
    height: i32,
    timeout: std::time::Duration,
) -> (Vec<u8>, usize) {
    let mut pixels = None;
    support::settle_until_within("the picture frame is painted", timeout, || {
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(area)).snapshot(
            &snapshot,
            f64::from(width),
            f64::from(height),
        );
        let Some(render) = snapshot.to_node() else {
            return false;
        };
        let surface = gtk4::cairo::ImageSurface::create(gtk4::cairo::Format::ARgb32, width, height)
            .expect("a surface");
        let cr = gtk4::cairo::Context::new(&surface).expect("a context");
        render.draw(&cr);
        drop(cr);
        let stride = usize::try_from(surface.stride()).expect("a stride");
        let data = surface.take_data().expect("the pixels").to_vec();
        if !data.chunks_exact(4).any(|pixel| pixel[3] != 0) {
            return false;
        }
        pixels = Some((data, stride));
        true
    });
    pixels.expect("the picture painted")
}

#[test]
#[ignore = "live session: requires a private GTK display"]
fn an_empty_picture_never_passes_frame_readiness() {
    if !tessera_ui_test_support::test_support::test_env::require_profile(
        "an_empty_picture_never_passes_frame_readiness",
        tessera_ui_test_support::test_support::test_env::DISPLAY_PROFILES,
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let area = gtk4::DrawingArea::new();
        let window = gtk4::Window::builder()
            .default_width(40)
            .default_height(40)
            .child(&area)
            .build();
        window.present();
        support::settle_until("the empty picture is mapped", || area.is_mapped());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            painted_picture(
                area.upcast_ref(),
                40,
                40,
                std::time::Duration::from_millis(100),
            );
        }));
        window.destroy();
        assert!(result.is_err(), "an empty picture must time out");
    });
}

fn root() -> NodeId {
    NodeId::root(Surface::Preferences).child("page")
}

/// Realizes the one-node tree of `node` with `drawn`, puts its drawing area in an undecorated
/// window of `width` x `height` and reads back what it paints.
fn paint(node: TreeNode, drawn: &DrawnValues, width: i32, height: i32, detach: bool) -> Pixels {
    gtk4::init().expect("GTK display is available");
    // Freeze the preview at its settled pose so the animation clock never races Xvfb layout.
    let prev_animations = gtk4::Settings::default().map(|settings| {
        let prev = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        prev
    });
    let id = node.id.clone();
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.LayoutPreviewGeometry")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    let mut realizer = Realizer::new(GtkFactory::new(
        &app,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| {}),
    ));
    realizer
        .realize(
            &Tree::new(node).expect("one node"),
            drawn,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the picture realizes");
    let area = realizer
        .factory()
        .native(&id)
        .expect("the node has its drawing area");
    // The compact form lets a spacing picture fill the page, while a capped layout preview keeps
    // `Align::Start`; force `Fill` here so every measurement reads the area filling the window.
    realizer.factory().set_compact(true);
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_halign(gtk4::Align::Fill);
    area.set_valign(gtk4::Align::Fill);
    // Detach when testing a capped painter on a canvas wider than its parent cap.
    let host = area.parent().unwrap_or_else(|| area.clone());
    let host = if detach {
        let holder = host
            .downcast::<gtk4::Box>()
            .expect("the preview has a holder");
        holder.remove(&area);
        area.clone().upcast()
    } else {
        host
    };
    let window = gtk4::Window::builder()
        .decorated(false)
        .default_width(width)
        .default_height(height)
        .child(&host)
        .build();
    window.present();
    support::settle_until("the picture is laid out", || {
        area.is_mapped() && area.width() == width && area.height() == height
    });
    let dark = tessera_ui_gtk_toolkit::preferences::style::scheme::is_dark(&area);
    let (data, stride) = painted_picture(&area, width, height, std::time::Duration::from_secs(5));
    window.close();
    if let (Some(prev), Some(settings)) = (prev_animations, gtk4::Settings::default()) {
        settings.set_gtk_enable_animations(prev);
    }
    Pixels { data, stride, dark }
}

fn near(actual: [u8; 4], expected: [u8; 4]) -> bool {
    actual.iter().zip(expected).all(|(a, e)| a.abs_diff(e) <= 2)
}

fn neutral_picture(
    node: &TreeNode,
    drawn: &DrawnValues,
    width: u32,
    height: u32,
    dark: bool,
) -> Vec<u8> {
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    let mut resolved = ResolvedNode::of(
        node,
        None,
        0,
        Position::Frame(tessera_ui::toolkit::layout::Rect {
            x: 0,
            y: 0,
            width,
            height,
        }),
        &Localizer::with_locale("en"),
        Rc::new(drawn.with_accent_in_force()),
    );
    resolved.compact = true;
    resolved
        .picture_artwork(PictureContext {
            dark,
            high_contrast: tessera_ui::EnvironmentAppearance::prefers_high_contrast(
                &tessera_ui_gtk_toolkit::preferences::GtkEnvironmentAppearance,
            ),
            size: (f64::from(width), f64::from(height)),
            playback: Playback::Still,
        })
        .and_then(|frame| frame.raster(width, height))
        .expect("neutral picture raster")
        .rgba
}

fn assert_neutral_picture(actual: &Pixels, expected: &[u8], width: usize, height: usize) {
    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) * 4;
            let p = &expected[i..i + 4];
            let rgb =
                [p[0], p[1], p[2]].map(|v| ((u16::from(v) * u16::from(p[3]) + 127) / 255) as u8);
            let observed = actual.at(x, y);
            assert!(
                observed[3].abs_diff(p[3]) <= 3
                    && observed[..3]
                        .iter()
                        .zip(rgb)
                        .all(|(a, b)| a.abs_diff(b) <= 3),
                "at ({x},{y}) GTK painted {observed:?}, neutral premultiplied {rgb:?} alpha {}",
                p[3]
            );
        }
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> PreviewRect {
    PreviewRect {
        x,
        y,
        width,
        height,
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_picture_sits_in_the_screen_area_the_core_declares() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    gtk4::test_synced(|| {
        let mut drawn = DrawnValues::DEFAULT;
        drawn.preview.area = Rect::new(0, 0, 80, 100).expect("a screen area");
        let node = layout_preview(&root(), "tall", LayoutId::Tall, &drawn);
        let pixels = paint(node.clone(), &drawn, 160, 100, true);
        let expected = neutral_picture(&node, &drawn, 160, 100, pixels.dark);
        assert_ne!(
            expected,
            neutral_picture(
                &layout_preview(&root(), "tall", LayoutId::Tall, &DrawnValues::DEFAULT),
                &DrawnValues::DEFAULT,
                160,
                100,
                pixels.dark
            ),
            "changing the declared area must change the neutral picture"
        );
        assert_neutral_picture(&pixels, &expected, 160, 100);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_ring_of_the_screen_frame_is_as_thick_as_the_core_says() {
    gtk4::test_synced(|| {
        let mut drawn = DrawnValues::DEFAULT;
        drawn.screen.ring_stroke = 8.0;
        drawn.screen.ring_ink = 1.0;
        drawn.screen.padding = 40.0;
        // Room between the ring and the windows, so only the fill and the ring show there.
        let pixels = paint(
            spacing_preview(&root(), PreviewSpacing::default(), &drawn),
            &drawn,
            420,
            270,
            false,
        );
        let (inside_ring, past_ring) = (pixels.at(6, 135), pixels.at(20, 135));
        assert!(
            inside_ring[3] >= 250,
            "the ring is opaque ink: {inside_ring:?}"
        );
        assert!(
            past_ring[3] < 200,
            "only the fill is left past it: {past_ring:?}"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_spacing_picture_shows_as_many_windows_as_the_core_says() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    gtk4::test_synced(|| {
        let spacing = PreviewSpacing {
            layout: LayoutId::Tall,
            ..PreviewSpacing::default()
        };
        let mut results = Vec::new();
        for count in [DrawnValues::DEFAULT.preview.spacing_windows, 1] {
            let mut drawn = DrawnValues::DEFAULT;
            drawn.preview.spacing_windows = count;
            let node = spacing_preview(&root(), spacing, &drawn);
            let pixels = paint(node.clone(), &drawn, 420, 270, false);
            let expected = neutral_picture(&node, &drawn, 420, 270, pixels.dark);
            assert_neutral_picture(&pixels, &expected, 420, 270);
            results.push(expected);
        }
        assert_ne!(
            results[0], results[1],
            "the neutral artwork changes with the window count"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shadow_of_a_floating_cell_has_the_colour_the_core_says() {
    gtk4::test_synced(|| {
        let mut drawn = DrawnValues::DEFAULT;
        drawn.thumbnail.shadow_color = PreviewColor(255, 0, 0);
        drawn.thumbnail.shadow_alpha = 1.0;
        let miniature = Miniature {
            layout: LayoutId::Tall,
            tiled: Vec::new(),
            floating: vec![MiniaturePiece {
                window: None,
                rect: rect(40.0, 20.0, 60.0, 40.0),
                letter: "A".to_owned(),
                main: false,
            }],
            hidden: 0,
            picture_aspect: None,
        };
        let node = TreeNode::new(root().child("miniature"), NodeKind::Preview)
            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH))
            .with_miniature(miniature);
        // 2 device pixels per logical unit: just under the cell's bottom edge (y 60) the first
        // shadow layer shows alone.
        let pixels = paint(node, &drawn, 320, 200, false);
        let shadow = pixels.at(140, 121);
        assert!(
            near(shadow, [255, 0, 0, 255]),
            "the shadow is red: {shadow:?}"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_diagram_is_stroked_in_the_accent_the_core_says() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let base = DrawnValues::DEFAULT;
        let mut results = Vec::new();
        for drawn in [base, base.with_accent(PreviewColor(230, 40, 70))] {
            let node = row_diagram(&root(), "pointer-warp", RowDiagram::SwapOnDrag);
            let pixels = paint(node.clone(), &drawn, 144, 96, false);
            let expected = neutral_picture(&node, &drawn, 144, 96, pixels.dark);
            assert_neutral_picture(&pixels, &expected, 144, 96);
            results.push(expected);
        }
        assert_ne!(
            results[0], results[1],
            "the diagram changes with the accent"
        );
    });
}
