// SPDX-License-Identifier: GPL-3.0-or-later
//! In the libadwaita look the spacing picture of the Spacing page is centred and at most
//! 420 px wide in a wide window, and fills the page in a narrow one. It follows the window,
//! not the section flag (which libadwaita always holds narrow: it keeps one column).
//!
//! the `x11` live session runs `env TESSERA_REQUIRE_ADWAITA=1 cargo test -p tessera-ui-adwaita
//! --test spacing_preview_width -- --test-threads=1`.

use crate::support;

use std::rc::Rc;

use crate::support::{adwaita_look, find_widget, settle_for, wait_until};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

/// Width, left offset and page width of the spacing picture in a window held `width` px wide.
fn picture_at(width: i32, id: &str) -> (i32, i32, i32) {
    let app = support::application(format!("app.tesseratiling.AdwSpacingWidth{id}"));
    let mut model =
        PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
    model.active_tab = SectionId::Spacing;
    let snapshot = model.clone();
    configure_application_with_look(
        &app,
        adwaita_look(),
        model,
        PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(()))),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app.windows()[0].clone();
    window.set_default_size(width, 900);
    tessera_ui_gtk_toolkit::preferences::hold_width(
        window
            .downcast_ref::<gtk4::ApplicationWindow>()
            .expect("the preferences window is an application window"),
        width,
    );
    window.present();
    settle_for(60, std::time::Duration::from_millis(10));
    let root = window.clone().upcast::<gtk4::Widget>();
    let picture = find_widget(&root, &|w| {
        w.has_css_class("spacing-preview") && w.is_mapped()
    })
    .expect("the spacing picture is shown");
    let page = picture.parent().expect("the picture sits in the page");
    // The page's column layout caps and centres the picture: where it sits is what counts, not
    // its own alignment (always `Fill`).
    let left = picture
        .compute_bounds(&page)
        .map_or(0, |b| b.x().round() as i32);
    let out = (picture.width(), left, page.width());
    window.destroy();
    out
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn spacing_picture_is_capped_when_wide_and_fills_when_narrow() {
    if !support::libadwaita_or_unrun("spacing_picture_is_capped_when_wide_and_fills_when_narrow") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let (wide, left, page) = picture_at(
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32,
            "Wide",
        );
        assert!(wide <= 420, "wide: the picture is {wide} px, at most 420");
        assert!(
            (left - (page - wide) / 2).abs() <= 1,
            "wide: the picture is centred ({left} px from the left, {wide} px in {page})"
        );
        let (narrow, left, page) = picture_at(400, "Narrow");
        assert_eq!(left, 0, "narrow: the picture fills");
        assert_eq!(narrow, page, "narrow: the picture is the page wide");
    });
}

#[test]
#[ignore = "live session: needs the private X11 display"]
fn spacing_preview_at_both_widths_on_gnome() {
    let name = "spacing_preview_at_both_widths_on_gnome";
    if !support::test_env::require_profile(name, &["x11-bare", "x11", "all"]) {
        support::test_env::unrun(name, "x11-bare|x11|all", "unsupported session profile");
    }
    if !support::libadwaita_or_unrun(name) {
        return;
    }
    support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = support::OpenPreferences::builder(adwaita_look())
            .id("AdwSpacingResize")
            .model(|model| model.active_tab = SectionId::Spacing)
            .size(1120, 780)
            .open();
        tessera_ui_linux_test_support::gtk::assert_spacing_after_resize(&open);
        open.window.destroy();
    });
}
