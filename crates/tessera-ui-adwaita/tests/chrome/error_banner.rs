// SPDX-License-Identifier: GPL-3.0-or-later
//! The not-saved banner of the libadwaita look is a highlighted notice inside the content,
//! under the title, clear of the sidebar, with "Try again" at its end.
//! Needs a display, no window manager: the `x11-bare` live session.

use crate::support;
const WIDTH: i32 = 1280;

use gtk4::prelude::*;

use crate::support::error_banner::{
    application, assert_banner_aligned_with_groups, assert_banner_has_title_detail_and_button,
    assert_banner_holds_its_text, assert_banner_in_content, assert_banner_is_filled_with_surface,
    assert_banner_is_highlighted, capture, window_with_failed_save,
};

/// The three parts the band shows after a refused save, in the language of the window: the
/// title, the detail under it and the caption of the retry button.
fn band_parts() -> (String, String, String) {
    let localizer = support::en_localizer();
    (
        localizer.text("ui-feedback-not-saved"),
        localizer.text("ui-feedback-not-saved-detail-hint"),
        localizer.text("ui-feedback-retry"),
    )
}

fn open(id: &str) -> (gtk4::Application, gtk4::ApplicationWindow) {
    crate::room::require_room(id, WIDTH);
    let app = application(id);
    let window = window_with_failed_save(&app, support::adwaita_look(), WIDTH);
    (app, window)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_banner_is_a_notice_inside_the_content_at_1280_px() {
    if !support::require_adwaita_display("the_banner_is_a_notice_inside_the_content_at_1280_px") {
        return;
    }

    crate::support::synced(|| {
        let (_app, window) = open("adw-content");
        let (title, detail, retry) = band_parts();
        assert_banner_has_title_detail_and_button(&window, &title, &detail, &retry);
        assert_banner_in_content(&window);
        assert_banner_holds_its_text(&window);
        assert_banner_aligned_with_groups(&window, 12.0);
        window.destroy();
    });
}

#[allow(deprecated)]
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_banner_is_highlighted_with_the_danger_colour_at_1280_px() {
    // The fill is `@card_bg_color`, which only the libadwaita style sheet defines: a session whose
    // GTK theme replaces it (the VM guests run Yaru) drops the declaration, so the test runs in
    // the private Xvfb profiles, which have no theme but libadwaita's.
    if !support::test_env::require_profile(
        "the_banner_is_highlighted_with_the_danger_colour_at_1280_px",
        &["x11-bare", "x11"],
    ) || !support::libadwaita_or_unrun(
        "the_banner_is_highlighted_with_the_danger_colour_at_1280_px",
    ) {
        return;
    }

    crate::support::synced(|| {
        let (_app, window) = open("adw-highlight");
        let (title, detail, retry) = band_parts();
        assert_banner_has_title_detail_and_button(&window, &title, &detail, &retry);
        // The strip takes the core's roles as the provider's table resolves them: its border in
        // `danger`, which the libadwaita look names `@error_color` and the theme in force
        // defines (the same colour as the GTK look reads back), its fill in the background of the
        // failure pair (the card).
        let error = tessera_ui_linux_test_support::adwaita::theme_named_color("error_color")
            .expect("the theme defines error_color");
        let danger = format!(
            "#{:02x}{:02x}{:02x}",
            (error[0] * 255.0).round() as u8,
            (error[1] * 255.0).round() as u8,
            (error[2] * 255.0).round() as u8
        );
        assert_banner_is_highlighted(&window, &[danger.as_str()]);
        // The fill is `@card_bg_color`, which libadwaita defines translucent over its window
        // background: the screen shows the card colour blended with `window_bg_color`.
        let lookup = |name: &str| {
            window
                .style_context()
                .lookup_color(name)
                .unwrap_or_else(|| panic!("libadwaita defines {name}"))
        };
        let (card, base) = (lookup("card_bg_color"), lookup("window_bg_color"));
        let blend =
            |top: f32, below: f32| (top * card.alpha() + below * (1.0 - card.alpha())) * 255.0;
        let surface = [format!(
            "#{:02x}{:02x}{:02x}",
            blend(card.red(), base.red()).round() as u8,
            blend(card.green(), base.green()).round() as u8,
            blend(card.blue(), base.blue()).round() as u8,
        )];
        assert_banner_is_filled_with_surface(
            &window,
            &surface.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        capture(&window, "adwaita-pt-BR-1-estado-erro-ao-salvar-1280");
        window.destroy();
    });
}
