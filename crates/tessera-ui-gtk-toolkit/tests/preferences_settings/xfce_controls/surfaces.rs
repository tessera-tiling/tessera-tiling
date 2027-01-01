// SPDX-License-Identifier: GPL-3.0-or-later
//! The painted corners of Xfce cards and the sidebar separator in both schemes.

use super::*;

/// The card around a group of rows has the corner of the core: both ends of its upper edge have the
/// colour of the edge exactly when the core declares a square corner.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_group_card_has_the_corner_of_the_core() {
    if !crate::test_env::require_profile(
        "the_xfce_group_card_has_the_corner_of_the_core",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        for (id, section, class) in [
            ("xfce.group", SectionId::Application, "tessera-group-frame"),
            ("xfce.identity", SectionId::About, "tessera-identity"),
        ] {
            let (_exclusive, open) = open_xfce(id, section, 1120);
            let card = mapped_with_class(&open.page(section), class)
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("the page {section:?} has no card {class}"));
            let (bytes, width, _) = paint_box(&open.window, &card);
            let [start, edge, end] = [0, width / 2, width - 1].map(|x| rgb(&bytes, width, x, 0));
            let radius =
                tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Xfce)
                    .card
                    .radius;
            for corner in [start, end] {
                assert_eq!(
                    corner == edge,
                    radius == 0,
                    "{class}: the core declares a corner of {radius}: corner {corner:?}, edge {edge:?}"
                );
            }
            open.window.destroy();
        }
    });
}

/// The line that sets the last group of the sidebar apart has the colour of the other lines, in
/// both schemes.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_sidebar_separator_has_the_line_colour() {
    if !crate::test_env::require_profile(
        "the_xfce_sidebar_separator_has_the_line_colour",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.separator", SectionId::Application, 1120);
        let sidebar = mapped_with_class(open.window.upcast_ref(), "tessera-sidebar")
            .into_iter()
            .next()
            .expect("the wide window has its sidebar");
        let line = descendants(&sidebar)
            .into_iter()
            .find(|widget| widget.is_mapped() && widget.is::<gtk4::Separator>())
            .expect("a line stands over the last group");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let mut light = None;
        for (theme, dark) in [("Greybird", false), ("Greybird-dark", true)] {
            settings.set_gtk_application_prefer_dark_theme(dark);
            settings.set_gtk_theme_name(Some(theme));
            // The class changes before the colours do: an old light theme is no dark one.
            settle_until("the window follows the theme and its line colour", || {
                open.window.has_css_class(DARK_CLASS) == dark
                    && light != Some(theme_color(&open.window, "@borders"))
            });
            pump_frames(&open.window, 3);
            let (bytes, width, _) = paint(&open.window, &line);
            let found = rgb(&bytes, width, width / 2, 0);
            let wanted = theme_color(&open.window, "@borders");
            light = Some(wanted);
            assert!(
                near(found, wanted, 3),
                "{theme}: the line is {found:?}, not {wanted:?}"
            );
        }
        settings.set_gtk_application_prefer_dark_theme(false);
        settings.set_gtk_theme_name(Some("Greybird"));
        open.window.destroy();
    });
}
