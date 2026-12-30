// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn artwork_gtk_hud_signs_match_neutral_status_pixels() {
    use tessera_ui::preview::artwork::{Artwork, Playback, SymbolPictureContext};
    use tessera_ui::toolkit::{
        component::{NodeKind, Symbol, TreeNode},
        factory::{Position, ResolvedNode},
        id::{NodeId, Surface},
        layout::Rect,
        names::{ColorScheme, DefaultThemePalette, DrawnText},
    };
    for (level, name) in [
        (Level::Warning, "hud-warning"),
        (Level::Failure, "hud-error"),
    ] {
        let mut drawn = DrawnValues::DEFAULT;
        drawn.hud.sign = 32;
        let tree = TreeNode::new(NodeId::root(Surface::Hud), NodeKind::Info)
            .with_drawn_text(DrawnText::HudTitle)
            .with_symbol(Symbol::Level(level));
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 32,
                height: 32,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            drawn.into(),
        );
        let picture = node
            .symbol_picture(SymbolPictureContext::of(
                &node,
                &DefaultThemePalette,
                ColorScheme::Light,
                false,
                tessera_ui::Design::Gnome,
                false,
                1.,
                &tessera_ui_tables::gtk::GnomeHig,
            ))
            .unwrap();
        let mut actual = cairo::ImageSurface::create(cairo::Format::ARgb32, 32, 32).unwrap();
        let cr = cairo::Context::new(&actual).unwrap();
        paint_sign(
            &cr,
            &picture,
            RectF {
                x: 0.,
                y: 0.,
                width: 32.,
                height: 32.,
            },
        );
        drop(cr);
        let mut expected = cairo::ImageSurface::create(cairo::Format::ARgb32, 32, 32).unwrap();
        let cr = cairo::Context::new(&expected).unwrap();
        let frame = Artwork::Status(name)
            .frame(false, None, None, Playback::Still)
            .unwrap()
            .paint(32, 32)
            .unwrap();
        crate::preferences::pictures::draw_artwork(&cr, &frame, 32., 32.);
        drop(cr);
        assert_eq!(
            &*actual.data().unwrap(),
            &*expected.data().unwrap(),
            "{level:?}"
        );
    }
}

#[test]
fn cairo_vector_painter_paints_on_image_surface() {
    let surface =
        cairo::ImageSurface::create(cairo::Format::ARgb32, 64, 64).expect("image surface");
    let cr = cairo::Context::new(&surface).expect("cairo context");
    let mut painter = CairoVectorPainter::new(&cr);
    painter.save();
    assert_eq!(painter.save_depth(), 1);
    painter.fill_rounded_rect(
        RectF {
            x: 4.0,
            y: 4.0,
            width: 24.0,
            height: 16.0,
        },
        4.0,
        Rgba {
            red: 10,
            green: 120,
            blue: 200,
            alpha: 1.0,
        },
    );
    painter.restore();
    assert_eq!(painter.save_depth(), 0);
}

/// One pixel of a Cairo image surface, which stores ARGB32 in BGRA byte order here.
fn painted_pixel(data: &[u8], stride: usize, x: usize, y: usize) -> [u8; 4] {
    let at = y * stride + x * 4;
    [data[at], data[at + 1], data[at + 2], data[at + 3]]
}

#[test]
fn gradient_runs_from_the_top_left_to_the_bottom_right_and_clips_the_corners() {
    use tessera_ui::toolkit::paint::RectF as RoundedRect;

    let mut surface =
        cairo::ImageSurface::create(cairo::Format::ARgb32, 64, 64).expect("image surface");
    let cr = cairo::Context::new(&surface).expect("cairo context");
    let mut painter = CairoVectorPainter::new(&cr);
    painter.fill_rounded_rect_gradient(
        RoundedRect {
            x: 8.0,
            y: 8.0,
            width: 48.0,
            height: 48.0,
        },
        12.0,
        Rgba {
            red: 255,
            green: 0,
            blue: 0,
            alpha: 1.0,
        },
        Rgba {
            red: 0,
            green: 0,
            blue: 255,
            alpha: 1.0,
        },
    );
    drop(cr);
    surface.flush();
    let stride = surface.stride() as usize;
    let data = surface.data().expect("the pixels");

    let near_start = painted_pixel(&data, stride, 14, 14);
    let near_end = painted_pixel(&data, stride, 50, 50);
    assert!(
        near_start[2] > near_end[2],
        "the gradient starts red at the top-left: {near_start:?} vs {near_end:?}"
    );
    assert!(
        near_end[0] > near_start[0],
        "and ends blue at the bottom-right: {near_start:?} vs {near_end:?}"
    );
    let corner = painted_pixel(&data, stride, 8, 8);
    assert_eq!(
        corner[3], 0,
        "the rounded corner stays outside the fill: {corner:?}"
    );
}
