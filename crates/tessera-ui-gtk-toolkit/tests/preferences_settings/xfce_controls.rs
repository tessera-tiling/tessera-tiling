// SPDX-License-Identifier: GPL-3.0-or-later
//! The Xfce look of the common controls, measured on the realized Application and Spacing pages
//! under Greybird: grey choosers, the strip of the narrow window and the spacing preview.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use std::sync::MutexGuard;

use tessera_ui_tables::gtk::{CHIP_CLASS, DARK_CLASS};

use crate::support::{
    OpenPreferences, application, configure_with_snapshot, descendants, exclusive,
    light_theme_named, pump_frames, section_stack, settle_until, theme_color,
};

/// The sRGB bytes of `widget` as the window paints it.
fn paint(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> (Vec<u8>, usize, usize) {
    paint_sized(
        window,
        widget,
        (widget.width().max(1), widget.height().max(1)),
    )
}

/// [`paint`] at the size of the border box, so a corner is drawn at its own radius.
fn paint_box(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> (Vec<u8>, usize, usize) {
    let bounds = widget
        .compute_bounds(widget)
        .expect("the widget is laid out");
    paint_sized(
        window,
        widget,
        (bounds.width() as i32, bounds.height() as i32),
    )
}

fn paint_sized(
    window: &gtk4::ApplicationWindow,
    widget: &gtk4::Widget,
    (w, h): (i32, i32),
) -> (Vec<u8>, usize, usize) {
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

/// The search results paint only their own card: the room for its shadow shows the window behind.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_search_results_stand_in_no_box() {
    if !crate::test_env::require_profile(
        "the_xfce_search_results_stand_in_no_box",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.results", SectionId::Application, 1120);
        let search = descendants(open.window.upcast_ref())
            .into_iter()
            .find_map(|w| w.downcast::<gtk4::SearchEntry>().ok())
            .expect("the window has a search field");
        search.set_text("spacing");
        let popover =
            || mapped_with_class(open.window.upcast_ref(), "tessera-search-results").pop();
        settle_until("the results open", || popover().is_some());
        pump_frames(&open.window, 3);
        let (bytes, w, h) = paint(&open.window, &popover().expect("the results are open"));
        let alpha = |x: usize, y: usize| bytes[(y * w + x) * 4 + 3];
        assert_eq!(alpha(w / 2, h / 2), 255, "the card is painted");
        let corners = [
            alpha(1, 1),
            alpha(w - 2, 1),
            alpha(1, h - 2),
            alpha(w - 2, h - 2),
        ];
        assert!(
            corners.iter().all(|alpha| *alpha < 32),
            "the corners around the card are painted: {corners:?}"
        );
    });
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
        let (_exclusive, open) = open_xfce("xfce.group", SectionId::Application, 1120);
        let card = mapped_with_class(&open.page(SectionId::Application), "tessera-group-frame")
            .into_iter()
            .next()
            .expect("the page has a card around a group of rows");
        let (bytes, width, _) = paint_box(&open.window, &card);
        let [start, edge, end] = [0, width / 2, width - 1].map(|x| rgb(&bytes, width, x, 0));
        let radius = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Xfce)
            .card
            .radius;
        for corner in [start, end] {
            assert_eq!(
                corner == edge,
                radius == 0,
                "the core declares a corner of {radius}: corner {corner:?}, edge {edge:?}"
            );
        }
        open.window.destroy();
    });
}

/// In both schemes of Greybird, the card around the shortcuts of the first window has the field
/// colour of the theme. A key cap has, at half its height, the middle colour of the button gradient
/// that the core declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_first_window_paints_its_card_and_its_key_caps_in_both_schemes() {
    if !crate::test_env::require_profile(
        "the_xfce_first_window_paints_its_card_and_its_key_caps_in_both_schemes",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        use tessera_ui::toolkit::{design_values::DesignValues, drawn::DrawnValues};

        let _exclusive = exclusive();
        light_theme_named("Greybird");
        let app = application("app.tesseratiling.test.preferences.xfce.first");
        let mut model = tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &tessera_i18n::Localizer::with_locale("en"),
        );
        model.drawn = DrawnValues::for_design(tessera_ui::Design::Xfce);
        model.welcome = Some(tessera_ui::preferences::Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let session = model.clone();
        configure_with_snapshot(
            &app,
            Rc::new(PlainLook::xfce()),
            model,
            move || session.clone(),
            |_| Ok(()),
        );
        app.activate_action(tessera_ui::PREFERENCES_ACTION, None);
        let window = app
            .windows()
            .pop()
            .and_downcast::<gtk4::ApplicationWindow>()
            .expect("the first window opens");
        let settings = gtk4::Settings::default().expect("GTK settings");
        // The light scheme last: no later test of the process starts in the dark one.
        for dark in [true, false] {
            settings.set_gtk_application_prefer_dark_theme(dark);
            // The theme name reloads the theme in the variant of the scheme.
            settings.set_gtk_theme_name(Some("Default"));
            settings.set_gtk_theme_name(Some("Greybird"));
            settle_until("the first window follows the scheme", || {
                window.has_css_class(DARK_CLASS) == dark
            });
            pump_frames(&window, 30);
            let cap = mapped_with_class(window.upcast_ref(), "keycap")
                .remove(0)
                .compute_bounds(&window)
                .expect("the key cap is laid out");
            let (pixels, width, _) = paint(&window, window.upcast_ref());
            let middle = (cap.y() + cap.height() / 2.0) as usize;
            // Beside the cap is the card; inside its border and before its letter is its face.
            let [card, face] =
                [cap.x() - 3.0, cap.x() + 3.0].map(|x| rgb(&pixels, width, x as usize, middle));
            let field = theme_color(&window, "@theme_base_color");
            assert!(
                near(card, field, 3),
                "dark={dark}: the card is {card:?}, the field of the theme {field:?}"
            );
            let [top, bottom] = <[f64; 2]>::from(DesignValues::XFCE_BUTTON_GRADIENT)
                .map(|shade| theme_color(&window, &format!("shade(@theme_bg_color, {shade})")));
            let halfway = std::array::from_fn(|part| top[part].midpoint(bottom[part]));
            assert!(
                near(face, halfway, 3),
                "dark={dark}: the key cap is {face:?}, halfway in its gradient is {halfway:?}"
            );
        }
        window.destroy();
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
    // The sidebar colour of the Xfce look (`rules.rs`) follows the theme.
    let sidebar = theme_color(&open.window, "shade(@theme_bg_color, 1.07)");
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

#[test]
#[ignore = "live session: needs the private X11 display"]
fn spacing_preview_at_both_widths_on_xfce() {
    if !crate::test_env::require_profile(
        "spacing_preview_at_both_widths_on_xfce",
        &["x11-bare", "x11", "all"],
    ) {
        crate::test_env::unrun(
            "spacing_preview_at_both_widths_on_xfce",
            "x11-bare|x11|all",
            "unsupported session profile",
        );
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.spacing", SectionId::Spacing, 1120);
        crate::support::assert_spacing_after_resize(&open);
        open.window.destroy();
    });
}

/// The Spacing preview of the Xfce window: one frame of 1 px and a radius of 12 px (nothing around
/// it draws a second one), inside the column at the wide width and the whole column when narrow.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_spacing_preview_has_one_frame_and_fits_the_column() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    if !crate::test_env::require_profile(
        "the_xfce_spacing_preview_has_one_frame_and_fits_the_column",
        &["x11-bare", "x11", "all"],
    ) {
        crate::test_env::unrun(
            "the_xfce_spacing_preview_has_one_frame_and_fits_the_column",
            "x11-bare|x11|all",
            "unsupported session profile",
        );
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
            let mut painted = None;
            settle_until("the spacing picture is painted", || {
                let frame = paint(&open.window, &picture);
                let mut pixels = frame.0.as_chunks::<4>().0.iter();
                let Some(first) = pixels.next() else {
                    return false;
                };
                if !pixels.any(|pixel| pixel != first) {
                    return false;
                }
                painted = Some(frame);
                true
            });
            let (bytes, w, h) = painted.expect("the spacing picture painted");
            let (mid_y, inner) = (h / 2, rgb(&bytes, w, 6, h / 2));
            let edge = rgb(&bytes, w, 0, mid_y);
            let second = rgb(&bytes, w, 1, mid_y);
            // The frame the core draws is the neutral artwork's: the picture keeps its edge
            // and nothing around it adds a second one. The resolved value comes from the
            // neutral raster, which this picture reproduces exactly.
            let neutral = {
                use tessera_ui::preferences::pages::previews::{spacing_of, spacing_preview};
                use tessera_ui::preview::artwork::Playback;
                use tessera_ui::toolkit::drawn::DrawnValues;
                use tessera_ui::toolkit::id::{NodeId, Surface};
                let drawn = DrawnValues::DEFAULT.with_accent_in_force();
                spacing_preview(
                    &NodeId::root(Surface::Preferences),
                    spacing_of(&open.model),
                    &drawn,
                )
                .preview
                .and_then(|frame| {
                    frame.artwork(&drawn, false, false, w as f64, h as f64, Playback::Still)
                })
                .and_then(|frame| frame.raster(w as u32, h as u32))
                .map(|raster| {
                    [0, 1, 6].map(|x| {
                        let at = (mid_y * w + x) * 4;
                        let [r, g, b, a] = <[u8; 4]>::try_from(&raster.rgba[at..at + 4]).unwrap();
                        // The raster keeps straight alpha; a GTK texture is premultiplied.
                        let color =
                            [r, g, b].map(|c| ((u16::from(c) * u16::from(a) + 127) / 255) as u8);
                        (color, a)
                    })
                })
                .expect("the neutral spacing raster")
            };
            let [want_edge, want_second, want_inner] = neutral.map(|(color, _)| color);
            let want_alpha = neutral.map(|(_, alpha)| alpha);
            let alpha = [0, 1, 6].map(|x| bytes[(mid_y * w + x) * 4 + 3]);
            assert!(
                near(edge, want_edge, 3)
                    && near(second, want_second, 3)
                    && near(inner, want_inner, 3)
                    && near(alpha, want_alpha, 3),
                "{label}: the frame is the neutral artwork's: edge {edge:?} vs {want_edge:?}, \
                 second {second:?} vs {want_second:?}, inside {inner:?} vs {want_inner:?}, \
                 alpha {alpha:?} vs {want_alpha:?}; \
                 texture {w}x{h}, scale {}, bounds {:?} ({chain:?})",
                picture.scale_factor(),
                picture.compute_bounds(&open.window),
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

fn drawn_near_the_corner(open: &OpenPreferences, widget: &gtk4::Widget, radius: usize) -> bool {
    let (bytes, width, _) = paint_box(&open.window, widget);
    let x = radius + 2;
    bytes[x * 4 + 3] > bytes[3] && bytes[(width - 1 - x) * 4 + 3] > bytes[(width - 1) * 4 + 3]
}

fn mapped_with_class(root: &gtk4::Widget, class: &str) -> Vec<gtk4::Widget> {
    descendants(root)
        .into_iter()
        .filter(|widget| widget.has_css_class(class) && widget.is_mapped())
        .collect()
}

/// The shortcut filter and monitor chips keep the core's control radius.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_chips_paint_pills_and_a_monitor_keeps_the_control_radius() {
    if !crate::test_env::require_profile(
        "the_xfce_chips_paint_pills_and_a_monitor_keeps_the_control_radius",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.chips", SectionId::Shortcuts, 1120);
        let radius = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Xfce)
            .control_radius as usize;
        let page = open.page(SectionId::Shortcuts);
        let segment = mapped_with_class(
            &page,
            tessera_ui::toolkit::names::AREA_SEGMENT_STYLE.trim_start_matches('.'),
        )
        .into_iter()
        .next()
        .expect("the shortcut filter is shown");
        pump_frames(&open.window, 3);
        assert!(mapped_with_class(&segment, CHIP_CLASS).len() >= 2);
        assert!(
            drawn_near_the_corner(&open, &segment, radius),
            "the filter ends are rounded too far"
        );

        // A tag is a pill: on its top row both ends start where the arc of its core radius does.
        let drawn = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Xfce);
        let tag = mapped_with_class(&open.page(SectionId::About), "tessera-pill-muted")
            .into_iter()
            .next()
            .expect("the About page shows a tag");
        pump_frames(&open.window, 3);
        let (bytes, tag_width, tag_height) = paint_box(&open.window, &tag);
        let reach = (drawn.areas.tag.radius as usize).min(tag_height / 2);
        // Where a corner of that radius crosses the middle of the top row of pixels.
        let arc = (reach as f64 - (reach as f64 - 0.25).sqrt()) as usize;
        let half = bytes[tag_width / 2 * 4 + 3] / 2;
        let covered = |x: &usize| bytes[x * 4 + 3] > half;
        let start = (0..tag_width).find(covered).expect("the tag is drawn");
        let end = tag_width - 1 - (0..tag_width).rfind(covered).expect("the tag is drawn");
        assert!(
            start >= arc && end >= arc,
            "a tag is not a pill: radius {reach}, ends at {start} and {end} px, arc at {arc}"
        );

        {
            let mut model = open.session.borrow_mut();
            model.monitor_move_targets = vec![(1, "Display 1".into()), (2, "Display 2".into())];
        }
        let page = open.page(SectionId::Session);
        let map = mapped_with_class(&page, "tessera-mon-nodes")
            .into_iter()
            .next()
            .expect("the monitor map is shown");
        pump_frames(&open.window, 3);
        let monitors = mapped_with_class(&map, CHIP_CLASS);
        assert!(!monitors.is_empty(), "the monitor map shows chips");
        for monitor in &monitors {
            assert!(
                drawn_near_the_corner(&open, monitor, radius),
                "a monitor is rounded too far"
            );
        }
    });
}

/// The tag of a custom layout that fails, as the window draws it in both themes: the ink reads
/// on the tint over whatever lies under it, after each switch of the same window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_failure_tag_reads_on_what_lies_under_it_in_both_themes() {
    if !crate::test_env::require_profile(
        "the_xfce_failure_tag_reads_on_what_lies_under_it_in_both_themes",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.failure", SectionId::Layouts, 1120);
        open.session.borrow_mut().layouts.custom_layouts =
            vec![tessera_ui::preferences::CustomLayoutRow {
                id: "broken".to_owned(),
                name: "broken.js".to_owned(),
                status: tessera_ui::preferences::CustomLayoutStatus::Fails("line 1".to_owned()),
            }];
        let page = open.page(SectionId::Layouts);
        let settings = gtk4::Settings::default().expect("GTK settings");
        for (theme, dark) in [
            ("Greybird", false),
            ("Greybird-dark", true),
            ("Greybird", false),
        ] {
            settings.set_gtk_application_prefer_dark_theme(dark);
            settings.set_gtk_theme_name(Some(theme));
            settle_until("the window follows the theme", || {
                open.window.has_css_class(DARK_CLASS) == dark
            });
            pump_frames(&open.window, 3);
            let tag = mapped_with_class(&page, "tessera-pill-failure").remove(0);
            let label = tag
                .downcast_ref::<gtk4::Label>()
                .expect("the tag is a label");
            assert_eq!(label.text(), "Error");
            assert_eq!(tag.accessible_role(), gtk4::AccessibleRole::Label);
            let ink = tag.color();
            assert!(ink.alpha() == 1.0, "{theme}: {ink}");
            let ink = [ink.red(), ink.green(), ink.blue()].map(|v| (255.0 * v).round() as u8);
            // The page is painted whole: the row may be scrolled out of the window.
            let bounds = tag.compute_bounds(&page).expect("the tag is laid out");
            let (pixels, width, _) = paint_box(&open.window, &page);
            let y = (bounds.y() + bounds.height() / 2.0) as usize;
            let fill = rgb(&pixels, width, bounds.x() as usize + 3, y);
            let ground = rgb(&pixels, width, bounds.x() as usize - 3, y);
            assert_ne!(fill, ground, "{theme}: the tint is not drawn");
            let ratio = tessera_ui::wcag::contrast_ratio(ink.map(f64::from), fill.map(f64::from));
            assert!(ratio >= 4.5, "{theme}: {ink:?} on {fill:?} is {ratio:.2}:1");
        }
        settings.set_gtk_application_prefer_dark_theme(false);
        settings.set_gtk_theme_name(Some("Greybird"));
    });
}

/// The ink of the search key and of a muted tag, as the window resolves it in each scheme.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_search_key_and_a_muted_tag_paint_the_muted_ink() {
    if !crate::test_env::require_profile(
        "the_xfce_search_key_and_a_muted_tag_paint_the_muted_ink",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.muted", SectionId::About, 1120);
        let key = mapped_with_class(open.window.upcast_ref(), "tessera-kbd")
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no search key in a window {} px wide", open.window.width()));
        let tag = mapped_with_class(&open.page(SectionId::About), "tessera-pill-muted").remove(0);
        let share = |widget: &gtk4::Widget| (widget.color().alpha() * 100.0).round() as i32;
        assert_eq!((share(&key), share(&tag)), (80, 80), "the light scheme");
        let (bytes, w, h) = paint_box(&open.window, &key);
        assert!(bytes[(h / 2 * w + 2) * 4 + 3] > 0, "the key is filled");
        open.window.add_css_class(DARK_CLASS);
        pump_frames(&open.window, 3);
        assert_eq!((share(&key), share(&tag)), (60, 66), "the dark scheme");
        // The class of a tag whose node asks for the text ink.
        tag.add_css_class("tessera-pill-ink");
        pump_frames(&open.window, 3);
        assert_eq!(share(&tag), 100, "the text ink in the dark scheme");
        open.window.remove_css_class(DARK_CLASS);
        pump_frames(&open.window, 3);
        assert_eq!(share(&tag), 100, "the text ink in the light scheme");
    });
}

#[test]
#[ignore = "live session: compare real Greybird paint"]
fn the_xfce_primary_label_reads_on_its_live_face_in_both_schemes() {
    if !crate::test_env::require_profile(
        "the_xfce_primary_label_reads_on_its_live_face_in_both_schemes",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.primary.pair", SectionId::Rules, 1120);
        let action = mapped_with_class(&open.page(SectionId::Rules), "suggested-action").remove(0);
        let native = gtk4::Button::with_label("Add rule");
        native.add_css_class("suggested-action");
        let reference = gtk4::ApplicationWindow::builder()
            .application(
                open.window
                    .application()
                    .as_ref()
                    .expect("the GTK application"),
            )
            .child(&native)
            .build();
        reference.present();
        action.set_sensitive(true);
        let pair = |window, button: &gtk4::Widget| {
            let (pixels, width, height) = paint_box(window, button);
            let fill = rgb(&pixels, width, 4, height / 2);
            let label = descendants(button)
                .into_iter()
                .find_map(|widget| widget.downcast::<gtk4::Label>().ok())
                .expect("the button has a caption");
            let ink = label.color();
            let channels =
                [ink.red(), ink.green(), ink.blue()].map(|value| (255.0 * value).round() as u8);
            let ratio =
                tessera_ui::wcag::contrast_ratio(channels.map(f64::from), fill.map(f64::from));
            (fill, channels, ratio)
        };
        let settings = gtk4::Settings::default().expect("GTK settings");
        let previous_dark = settings.is_gtk_application_prefer_dark_theme();
        let mut ratios = [0.0; 2];
        for (index, dark) in [false, true].into_iter().enumerate() {
            settings.set_gtk_application_prefer_dark_theme(dark);
            settings.set_gtk_theme_name(Some("Default"));
            settings.set_gtk_theme_name(Some("Greybird"));
            pump_frames(&open.window, 30);
            pump_frames(&reference, 3);
            let native_pair = pair(&reference, native.upcast_ref());
            let app_pair = pair(&open.window, &action);
            use std::io::Write as _;
            writeln!(
                std::io::stdout().lock(),
                "Greybird dark={dark}: native {native_pair:?}; Tessera {app_pair:?}"
            )
            .expect("write Greybird comparison");
            ratios[index] = app_pair.2;
        }
        settings.set_gtk_application_prefer_dark_theme(previous_dark);
        reference.close();
        assert!(
            ratios.into_iter().all(|ratio| ratio >= 4.5),
            "primary caption contrast in light and dark: {ratios:?}"
        );
    });
}
#[test]
#[ignore = "live session: reads the focus edge in Greybird dark"]
fn the_xfce_layout_row_focus_ring_reads_on_its_dark_ground() {
    tessera_ui_test_support::test_support::test_env::require_gtk_live_route();
    if !crate::test_env::require_profile(
        "the_xfce_layout_row_focus_ring_reads_on_its_dark_ground",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.cycle.focus", SectionId::Layouts, 1120);
        let settings = gtk4::Settings::default().expect("GTK settings");
        settings.set_gtk_application_prefer_dark_theme(true);
        settings.set_gtk_theme_name(Some("Default"));
        settings.set_gtk_theme_name(Some("Greybird"));
        let previous = tessera_ui::accent::user_accent();
        tessera_ui::plugin::notify_accent(Some([0x7b, 0x3f, 0xb3]));
        let page = open.page(SectionId::Layouts);
        settle_until("a layout row is mapped", || {
            !mapped_with_class(&page, "tessera-cycle-row").is_empty()
        });
        let row = mapped_with_class(&page, "tessera-cycle-row").remove(0);
        assert!(row.grab_focus());
        open.window.set_focus_visible(true);
        pump_frames(&open.window, 30);
        assert!(open.window.has_css_class(DARK_CLASS) && row.has_visible_focus());
        let expected = tessera_ui::toolkit::focus_ring::color(true);
        let bounds = row.compute_bounds(&open.window).expect("row is laid out");
        let (x, y) = (
            bounds.x().floor() as usize,
            (bounds.y() + bounds.height() / 2.0).floor() as usize,
        );
        let (pixels, w, _) = paint(&open.window, open.window.upcast_ref());
        let edge = rgb(&pixels, w, x + 1, y);
        let ground = rgb(&pixels, w, x + 7, y);
        settings.set_gtk_application_prefer_dark_theme(false);
        tessera_ui::plugin::notify_accent(previous);
        assert!(
            near(edge, expected, 3),
            "row edge {edge:?} at ({},{y}) is not the accent ring {expected:?}; ground {ground:?}, row bounds {bounds:?}",
            x + 1
        );
        let ratio = tessera_ui::wcag::contrast_ratio(edge.map(f64::from), ground.map(f64::from));
        assert!(
            ratio >= 3.0,
            "row edge {edge:?} on {ground:?}: {ratio:.2}:1"
        );
    });
}

/// The primary button paints the accent fill the core takes from the GTK accent, and the faded
/// fill of the theme while it is disabled. The enabled colours are pinned: the core's fill holds
/// the contrast of its label, which the gradient of the prototype does not.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_xfce_primary_button_paints_the_core_accent_fill_unless_disabled() {
    if !crate::test_env::require_profile(
        "the_xfce_primary_button_paints_the_core_accent_fill_unless_disabled",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let (_exclusive, open) = open_xfce("xfce.primary", SectionId::Rules, 1120);
        let button = mapped_with_class(&open.page(SectionId::Rules), "suggested-action").remove(0);
        let fill = || {
            let (bytes, w, h) = paint_box(&open.window, &button);
            rgb(&bytes, w, 4, h / 2)
        };
        for (theme, enabled, disabled_fill) in [
            ("light", [29, 108, 210], [62, 146, 234]),
            ("dark", [120, 174, 237], [18, 82, 149]),
        ] {
            let settings = gtk4::Settings::default().expect("GTK settings");
            settings.set_gtk_application_prefer_dark_theme(theme == "dark");
            // The theme name reloads the theme in the variant of the scheme.
            settings.set_gtk_theme_name(Some("Default"));
            settings.set_gtk_theme_name(Some("Greybird"));
            button.set_sensitive(true);
            pump_frames(&open.window, 30);
            assert!(near(fill(), enabled, 6), "{theme}: {:?}", fill());
            button.set_sensitive(false);
            pump_frames(&open.window, 30);
            assert!(
                near(fill(), disabled_fill, 6),
                "{theme} disabled: {:?}",
                fill()
            );
        }
    });
}

/// Read the displayed frame. A new snapshot would repaint the stale strip away.
#[test]
#[ignore = "live session: needs the private X11 display"]
fn the_xfce_spacing_gap_is_clean_after_narrowing() {
    if !crate::test_env::require_profile(
        "the_xfce_spacing_gap_is_clean_after_narrowing",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        use crate::support::{capture, origin, spin, test_display};
        assert_eq!(std::env::var("DISPLAY").unwrap(), test_display());
        let (_exclusive, open) = open_xfce("xfce.gap", SectionId::Spacing, 1120);
        let window = &open.window;
        assert_eq!(window.width(), 1120);
        assert_eq!(window.scale_factor(), 1);
        tessera_ui_gtk_toolkit::preferences::hold_width(window, 430);
        settle_until("the window narrowed", || window.width() == 430);
        // Let allocation and paint finish without queuing another draw.
        spin(std::time::Duration::from_millis(500));
        let page = open.page(SectionId::Spacing);
        let picture = crate::support::find_widget(&page, &|w| {
            w.has_css_class("spacing-preview") && w.is_mapped()
        })
        .expect("the preview is shown");
        let surface = window
            .surface()
            .and_downcast::<gdk4_x11::X11Surface>()
            .unwrap();
        let (x, y) = origin(surface.xid());
        let (dx, dy) = window.surface_transform();
        let bounds = picture.compute_bounds(window).unwrap();
        let left = x + (dx + f64::from(bounds.x())).round() as u32;
        let bottom = y + (dy + f64::from(bounds.y() + bounds.height())).round() as u32;
        // Leave the outer corners and scrollbar out. Greybird painted #cecece
        // throughout the gap on Xfce. Sample the trailing background for other versions.
        let width = picture.width() as u32 - 16;
        let gap = capture(left + 8, bottom + 1, width, 8);
        let background = &gap[gap.len() - 3..];
        assert!(background.iter().all(|&channel| channel > 153));
        for (index, pixel) in gap.as_chunks::<3>().0.iter().enumerate() {
            assert_eq!(pixel, background, "ink in the gap at pixel {index}");
        }

        // A constant request would place the heading using the previous width
        // even when the renderer happens to repaint the entire window.
        let height = |width| picture.measure(gtk4::Orientation::Vertical, width).1;
        assert!(height(picture.width() / 2) < height(picture.width()));
    });
}
