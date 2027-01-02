// SPDX-License-Identifier: GPL-3.0-or-later
//! The shipped SVG icon must decode without a session.
//!
//! [`tessera_ui::ICON_SVG`] is the application icon the packages install; the
//! decode path is the same GdkPixbuf loader `gdk::Texture` uses, but it runs
//! headlessly, so this test proves the bytes really are a loadable image and not
//! just well-formed XML.

use gtk4::gdk_pixbuf::prelude::*;
use tessera_ui::hud::{BADGE_RGBA, BADGE_RGBA_SIDE};

#[test]
fn icon_svg_decodes_into_a_pixbuf_without_a_display() {
    let loader = gtk4::gdk_pixbuf::PixbufLoader::new();
    loader.set_size(48, 48);
    loader
        .write(tessera_ui::ICON_SVG.as_bytes())
        .expect("the shipped SVG decodes through GdkPixbuf");
    loader.close().expect("the SVG loader finishes the frame");

    let pixbuf = loader.pixbuf().expect("one decoded frame");
    assert_eq!(
        (pixbuf.width(), pixbuf.height()),
        (48, 48),
        "the loader honours the requested size"
    );
    assert!(
        pixbuf
            .pixel_bytes()
            .is_some_and(|pixels| !pixels.is_empty()),
        "the frame carries pixels"
    );
}

/// Alpha of the pixel at (`x`, `y`) when `svg` is rendered at 48x48.
fn alpha_at(svg: &str, x: usize, y: usize) -> u8 {
    let loader = gtk4::gdk_pixbuf::PixbufLoader::new();
    loader.set_size(48, 48);
    loader.write(svg.as_bytes()).expect("the SVG decodes");
    loader.close().expect("the SVG loader finishes the frame");
    let pixbuf = loader.pixbuf().expect("one decoded frame");
    assert_eq!(pixbuf.n_channels(), 4, "the frame has an alpha channel");
    let bytes = pixbuf.pixel_bytes().expect("the frame carries pixels");
    bytes[y * pixbuf.rowstride() as usize + x * 4 + 3]
}

/// The stained glass is opaque, so the icon looks the same on any background (the HUD's dark
/// card included); only the corners outside the rounded tile are clear.
#[test]
fn app_icon_tile_is_opaque_inside_its_rounded_corners() {
    // (9, 9) lies inside the tile, on the teal glass; (0, 0) outside the rounded corner.
    assert_eq!(alpha_at(tessera_ui::ICON_SVG, 9, 9), 255);
    assert_eq!(alpha_at(tessera_ui::ICON_SVG, 0, 0), 0);
}

/// The pixels for a library without an SVG renderer show the same drawing as the icon.
#[test]
fn the_pixels_of_the_badge_are_the_application_icon() {
    let side = i32::try_from(BADGE_RGBA_SIDE).expect("a small image");
    let loader = gtk4::gdk_pixbuf::PixbufLoader::new();
    loader.set_size(side, side);
    loader
        .write(tessera_ui::ICON_SVG.as_bytes())
        .expect("the SVG decodes");
    loader.close().expect("the SVG loader finishes the frame");
    let icon = loader.pixbuf().expect("one decoded frame");
    assert_eq!((icon.n_channels(), icon.rowstride()), (4, side * 4));
    let icon = icon.pixel_bytes().expect("the frame carries pixels");
    assert_eq!(icon.len(), BADGE_RGBA.len());
    let apart: u64 = icon
        .iter()
        .zip(BADGE_RGBA)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum();
    // Renderers differ at soft edges only; the mark for small sizes is 30 apart.
    assert!(
        apart < 2 * BADGE_RGBA.len() as u64,
        "{apart} over {} bytes",
        BADGE_RGBA.len()
    );
}
