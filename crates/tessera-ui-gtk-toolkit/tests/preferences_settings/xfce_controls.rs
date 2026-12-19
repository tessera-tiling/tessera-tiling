// SPDX-License-Identifier: GPL-3.0-or-later
//! The Xfce look of the common controls, measured on the realized Application and Spacing pages
//! under Greybird: grey choosers, the strip of the narrow window and the spacing preview.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use std::sync::MutexGuard;

use tessera_ui_tables::gtk::DARK_CLASS;

use crate::support::{
    OpenPreferences, descendants, exclusive, light_theme_named, pump_frames, section_stack,
    settle_until,
};

/// The sRGB bytes of `widget` as the window paints it.
fn paint(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> (Vec<u8>, usize, usize) {
    let (w, h) = (widget.width().max(1), widget.height().max(1));
    let snapshot = gtk4::Snapshot::new();
    gtk4::gdk::prelude::PaintableExt::snapshot(
        &gtk4::WidgetPaintable::new(Some(widget)),
        &snapshot,
        f64::from(w),
        f64::from(h),
    );
    let node = snapshot.to_node().expect("the widget paints");
    let texture = window
        .native()
        .and_then(|native| native.renderer())
        .expect("a renderer")
        .render_texture(
            &node,
            Some(&gtk4::graphene::Rect::new(0.0, 0.0, w as f32, h as f32)),
        );
    let (tw, th) = (texture.width() as usize, texture.height() as usize);
    let mut bytes = vec![0u8; tw * th * 4];
    texture.download(&mut bytes, tw * 4);
    (bytes, tw, th)
}

fn rgb(bytes: &[u8], width: usize, x: usize, y: usize) -> [u8; 3] {
    let at = (y * width + x) * 4;
    [bytes[at + 2], bytes[at + 1], bytes[at]]
}

fn near(a: [u8; 3], b: [u8; 3], tolerance: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= tolerance)
}

/// An Xfce window under light Greybird on `section`, `width` logical px wide, shown and styled.
/// The guard holds the process-wide GTK settings for as long as the test reads the window.
fn open_xfce(
    id: &str,
    section: SectionId,
    width: i32,
) -> (MutexGuard<'static, ()>, OpenPreferences) {
    let exclusive = exclusive();
    light_theme_named("Greybird");
    let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
        .id(id)
        .size(width, 800)
        .open();
    section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
    open.window.present();
    let page = open.page(section);
    // GTK reloads the theme after the settings change: until then the window keeps the dark
    // colours, the light ink of the dark theme among them.
    settle_until("the Xfce page is shown in the light scheme", || {
        let ink = open.window.color();
        page.is_mapped()
            && !open.window.has_css_class(DARK_CLASS)
            && ink.red() + ink.green() + ink.blue() < 1.5
    });
    // Mapped is not laid out: the strip takes its height and border on the next frames.
    pump_frames(&open.window, 3);
    (exclusive, open)
}

/// A chooser is grey like a button, 24 px high, with its arrow at the end.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_xfce_chooser_is_a_grey_button_with_a_trailing_arrow() {
    if !crate::test_env::require_profile(
        "a_xfce_chooser_is_a_grey_button_with_a_trailing_arrow",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.chooser", SectionId::Application, 1120);
        let page = open.page(SectionId::Application);
        let chooser = descendants(&page)
            .into_iter()
            .find_map(|w| w.downcast::<gtk4::DropDown>().ok())
            .expect("the page has a chooser");
        // The row may stretch the chooser; what shows is its button.
        let button = chooser
            .first_child()
            .and_downcast::<gtk4::Widget>()
            .expect("the chooser button");
        assert!(
            (button.height() - 24).abs() <= 1,
            "the chooser button is {} px high, the prototype draws 24",
            button.height()
        );
        let arrow = descendants(chooser.upcast_ref::<gtk4::Widget>())
            .into_iter()
            .find(|w| w.css_name() == "arrow")
            .expect("the chooser has an arrow");
        let at = arrow
            .compute_bounds(&chooser)
            .expect("the arrow has bounds")
            .x();
        assert!(
            at > chooser.width() as f32 / 2.0,
            "the arrow is at {at} of {} px: it does not trail",
            chooser.width()
        );
        let (bytes, w, h) = paint(&open.window, &button);
        let centre = rgb(&bytes, w, 6, h / 2);
        assert!(
            centre[0].abs_diff(centre[1]) <= 4 && centre[1].abs_diff(centre[2]) <= 4,
            "the chooser is not grey: {centre:?}"
        );
    });
}

/// The narrow window shows a strip under its header in the colour of the sidebar, with a 1 px
/// border under it and the grey chooser in it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_narrow_window_has_a_sidebar_coloured_strip_with_a_grey_chooser() {
    if !crate::test_env::require_profile(
        "the_xfce_narrow_window_has_a_sidebar_coloured_strip_with_a_grey_chooser",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| assert_strip(&open_xfce("xfce.strip", SectionId::Application, 640).1));
}

/// A dark scheme left on by an earlier test of the same process does not reach the strip.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
#[allow(deprecated)]
fn the_xfce_strip_keeps_the_sidebar_colour_after_a_dark_scheme() {
    if !crate::test_env::require_profile(
        "the_xfce_strip_keeps_the_sidebar_colour_after_a_dark_scheme",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        gtk4::Settings::default()
            .expect("GTK settings")
            .set_gtk_application_prefer_dark_theme(true);
        assert_strip(&open_xfce("xfce.strip.dark", SectionId::Application, 640).1);
    });
}

/// The strip is the sidebar colour with a border under it, and its chooser is grey.
fn assert_strip(open: &OpenPreferences) {
    let root = open.window.upcast_ref::<gtk4::Widget>();
    let strip = crate::support::find_widget(root, &|w| w.has_css_class("tessera-compact-nav"))
        .expect("the narrow window has its strip");
    assert!(
        strip.is_mapped() && strip.height() > 0,
        "the strip is shown"
    );
    let (bytes, w, h) = paint(&open.window, &strip);
    // The sidebar colour of the Xfce look (`rules.rs`).
    let sidebar = [0xda, 0xe0, 0xe6];
    let tint = rgb(&bytes, w, w - 4, 2);
    assert!(
        near(tint, sidebar, 3),
        "the strip is {tint:?}, the sidebar is {sidebar:?}"
    );
    let border = rgb(&bytes, w, w - 4, h - 1);
    assert!(
        border[0] + 10 < tint[0],
        "no border under the strip: {border:?} under {tint:?}"
    );
    let chooser = descendants(&strip)
        .into_iter()
        .find_map(|w| w.downcast::<gtk4::DropDown>().ok())
        .expect("the strip has the section chooser");
    let (cbytes, cw, ch) = paint(&open.window, chooser.upcast_ref());
    let centre = rgb(&cbytes, cw, 6, ch / 2);
    assert!(
        centre[0].abs_diff(centre[1]) <= 4 && centre[1].abs_diff(centre[2]) <= 4,
        "the chooser is not grey: {centre:?}"
    );
}

/// The Spacing preview of the Xfce window: one frame of 1 px and a radius of 12 px (nothing around
/// it draws a second one), inside the column at the wide width and the whole column when narrow.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_spacing_preview_has_one_frame_and_fits_the_column() {
    if !crate::test_env::require_profile(
        "the_xfce_spacing_preview_has_one_frame_and_fits_the_column",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        for (width, label) in [(1120, "wide"), (400, "narrow")] {
            let (_exclusive, open) = open_xfce("xfce.preview", SectionId::Spacing, width);
            let page = open.page(SectionId::Spacing);
            let picture = crate::support::find_widget(&page, &|w| {
                w.has_css_class("spacing-preview") && w.is_mapped()
            })
            .expect("the preview is shown");
            let mut chain = Vec::new();
            let mut up = picture.parent();
            while let Some(widget) = up {
                if widget == page {
                    break;
                }
                chain.push(format!(
                    "{}{:?}",
                    widget.css_name(),
                    widget
                        .css_classes()
                        .iter()
                        .map(|c| c.as_str())
                        .collect::<Vec<_>>()
                ));
                up = widget.parent();
            }
            if label == "wide" {
                assert!(
                    picture.width() > 0 && picture.width() <= page.width(),
                    "wide: the preview is {} px, the column {} ({chain:?})",
                    picture.width(),
                    page.width()
                );
            } else {
                assert_eq!(
                    picture.width(),
                    page.width(),
                    "narrow: the preview is not the column wide ({chain:?})"
                );
            }
            let (bytes, w, h) = paint(&open.window, &picture);
            let (mid_y, inner) = (h / 2, rgb(&bytes, w, 6, h / 2));
            let edge = rgb(&bytes, w, 0, mid_y);
            let second = rgb(&bytes, w, 1, mid_y);
            let distance: u16 = (0..3).map(|c| u16::from(edge[c].abs_diff(inner[c]))).sum();
            assert!(
                distance >= 12,
                "{label}: no 1 px border: edge {edge:?}, inside {inner:?} ({chain:?})"
            );
            assert!(
                near(second, inner, 3),
                "{label}: a second frame: {second:?} next to the border, inside {inner:?} ({chain:?})"
            );
            assert!(
                bytes[3] < 255,
                "{label}: the corner is square, not the 12 px radius (alpha {})",
                bytes[3]
            );
            open.window.destroy();
        }
    });
}
