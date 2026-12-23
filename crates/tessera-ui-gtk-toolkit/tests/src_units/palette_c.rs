// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/palette.rs: mod status_colour_tests
use crate::support::test_helpers::{
    StyleProviderGuard, TestWindow, assert_rgba_near, custom_drawn, display_test, paint_widget,
    pixel_rgb,
};
use gtk4::prelude::*;
use tessera_ui::preview::PreviewColor;
use tessera_ui_gtk_toolkit::preferences::style::palette::Palette;
use tessera_ui_gtk_toolkit::preferences::style::{WINDOW_CLASS, stylesheet};

/// The danger of the rules is the theme's `@error_color` by name, and the failure banner
/// paints the colour the theme defines, not a fixed one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn danger_follows_theme_error_colour() {
    let drawn = custom_drawn();
    let palette = Palette::new(&drawn.light, false);
    assert_eq!(palette.danger, "@error_color");
    assert!(palette.toast_error.contains("@error_color"));

    display_test("danger_follows_theme_error_colour", move || {
        let theme = "@define-color error_color #ff00ff;\n@define-color window_fg_color #101010;\n";
        let css = format!("{theme}{}", stylesheet(&drawn));
        let _guard = StyleProviderGuard::install_with_theme(&css, None);
        let win = TestWindow::new(&[WINDOW_CLASS]);
        let banner = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        banner.add_css_class("tessera-banner");
        banner.add_css_class("tessera-drawn-failure");
        let icon = gtk4::Image::from_icon_name("dialog-error-symbolic");
        icon.add_css_class("tessera-notice-icon");
        banner.append(&icon);
        banner.set_size_request(40, 40);
        win.window.set_child(Some(&banner));
        win.present_and_settle();
        let (bytes, w, h) = paint_widget(&win.window, &banner);
        let danger = PreviewColor(0xff, 0x00, 0xff);
        assert_rgba_near(icon.color(), danger, "failure icon");
        for x in [0, 1, w - 1] {
            assert_ne!(pixel_rgb(&bytes, w, x, h / 2), [255, 0, 255]);
        }
    });
}
