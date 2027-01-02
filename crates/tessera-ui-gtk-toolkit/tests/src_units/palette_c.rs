// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/palette.rs: mod status_colour_tests
use crate::support::test_helpers::{
    StyleProviderGuard, custom_drawn, display_test, paint_widget, pixel_rgb,
};
use gtk4::prelude::*;
use std::rc::Rc;
use tessera_ui::preview::artwork::{Artwork, Playback};
use tessera_ui::toolkit::component::{Level, Symbol};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::preferences::style::palette::Palette;
use tessera_ui_gtk_toolkit::preferences::style::stylesheet;

/// A real failure banner paints the semantic status artwork, not the theme's error colour.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn danger_follows_theme_error_colour() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    let drawn = custom_drawn();
    let palette = Palette::new(&drawn.light, false);
    assert_eq!(palette.danger, "@error_color");
    assert!(palette.toast_error.contains("@error_color"));

    display_test("danger_follows_theme_error_colour", move || {
        let theme = "@define-color error_color #ff00ff;\n@define-color window_fg_color #101010;\n";
        let css = format!("{theme}{}", stylesheet(&drawn));
        let _guard = StyleProviderGuard::install_with_theme(&css, None);
        let app = tessera_ui_linux_test_support::gtk::error_banner::application("status_color");
        let window = tessera_ui_linux_test_support::gtk::error_banner::window_with_failed_save(
            &app,
            Rc::new(PlainLook::xfce()),
            800,
        );
        let banner = tessera_ui_linux_test_support::gtk::error_banner::banner(&window)
            .expect("the failed save shows its banner");
        let icon = banner.first_child().expect("the banner has a status glyph");
        let size = icon.width().min(icon.height()) as u32;
        let expected = Artwork::symbol(Symbol::Level(Level::Failure), true)
            .and_then(|art| art.frame(false, None, None, Playback::Still))
            .and_then(|frame| frame.raster(size, size))
            .expect("the neutral failure artwork");
        let expected = expected
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] == 255)
            .max_by_key(|pixel| pixel[..3].iter().max().unwrap() - pixel[..3].iter().min().unwrap())
            .expect("the failure artwork has an opaque pixel");
        let window_widget: gtk4::Window = window.clone().upcast();
        let (pixels, _, _) = paint_widget(&window_widget, &icon);
        assert!(
            pixels.as_chunks::<4>().0.iter().any(|pixel| {
                pixel[2].abs_diff(expected[0]) <= 3
                    && pixel[1].abs_diff(expected[1]) <= 3
                    && pixel[0].abs_diff(expected[2]) <= 3
            }),
            "the realized failure glyph must paint the approved status colour"
        );
        let (bytes, w, h) = paint_widget(&window_widget, &banner);
        for x in [0, 1, w - 1] {
            assert_ne!(pixel_rgb(&bytes, w, x, h / 2), [255, 0, 255]);
        }
        window.destroy();
    });
}
