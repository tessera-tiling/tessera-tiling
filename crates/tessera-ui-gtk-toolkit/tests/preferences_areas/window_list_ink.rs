// SPDX-License-Identifier: GPL-3.0-or-later
//! The window list of the XFCE Areas page reads in light and in dark: the ink of a row against
//! the fill the realized list paints under it.

use super::fixture::*;
use crate::support;
use tessera_ui::Design;
use tessera_ui::toolkit::drawn::DrawnValues;

fn xfce_model() -> PreferencesModel {
    let mut model = model();
    model.drawn = DrawnValues::for_design(Design::Xfce);
    model
}

/// The sRGB bytes the list paints at its left edge, inside the outline, and the ink of the first
/// row title.
fn fill_and_ink(window: &gtk4::ApplicationWindow) -> ([u8; 3], [f64; 3]) {
    let root = window.upcast_ref::<gtk4::Widget>();
    let list = support::find_widget(root, &|widget| widget.has_css_class("tessera-window-list"))
        .expect("the window list");
    let title = label_showing(&list, "Firefox").expect("the title of the first window");
    let snapshot = gtk4::Snapshot::new();
    gtk4::WidgetPaintable::new(Some(&list)).snapshot(
        &snapshot,
        f64::from(list.width()),
        f64::from(list.height()),
    );
    let node = snapshot.to_node().expect("the list paints");
    let texture = window
        .native()
        .and_then(|native| native.renderer())
        .expect("a renderer")
        .render_texture(&node, None);
    let mut bytes = vec![0u8; texture.width() as usize * texture.height() as usize * 4];
    texture.download(&mut bytes, texture.width() as usize * 4);
    let at = (list.height() as usize / 2 * texture.width() as usize + 3) * 4;
    let ink = title.color();
    (
        [bytes[at + 2], bytes[at + 1], bytes[at]],
        [
            f64::from(ink.red()),
            f64::from(ink.green()),
            f64::from(ink.blue()),
        ],
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_list_ink_reads_against_its_fill_in_light_and_dark() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.set_gtk_theme_name(Some("Greybird"));
        for dark in [false, true] {
            settings.set_gtk_application_prefer_dark_theme(dark);
            let app =
                support::application(format!("app.tesseratiling.test.window_list_ink.{dark}"));
            let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
                &app,
                &tessera_ui_gtk_toolkit::preferences::PlainLook::xfce(),
                &tessera_ui_gtk_toolkit::PreferencesServices::new(
                    Rc::new(xfce_model),
                    Rc::new(|_| Ok(())),
                )
                .with_open_windows(Rc::new(windows)),
            );
            window.present();
            support::settle_for(30, std::time::Duration::from_millis(10));
            let (fill, ink) = fill_and_ink(&window);
            let ratio =
                tessera_ui::wcag::contrast_ratio(fill.map(f64::from), ink.map(|c| c * 255.0));
            assert!(
                ratio >= 4.5,
                "dark={dark}: ink {ink:?} on fill {fill:?} is {ratio:.2}:1, window classes {:?}, theme {:?}, colour scheme {:?}",
                window.css_classes(),
                settings.gtk_theme_name(),
                settings.property_value("gtk-interface-color-scheme")
            );
            window.close();
        }
    });
}
