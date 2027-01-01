// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/scheme.rs: mod tests {
use crate::support::stand_in;
use crate::support::test_helpers::{
    DARK_THEME_COLORS, THEME_COLORS, TestWindow, default_guard, display_test, paint_widget,
    pixel_bgra, pixel_rgb, rgb_f64, rgba_f64, scheme_window, settle, settle_frames,
};
use gtk4::prelude::*;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::style::WINDOW_CLASS;
use tessera_ui_gtk_toolkit::preferences::style::scheme::*;
use tessera_ui_gtk_toolkit::preferences::style::{XFCE_CLASS, use_system_accent};
use tessera_ui_tables::gtk::{CARD_CLASS, DARK_CLASS, SECONDARY_CLASS};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preview_uses_window_scheme() {
    display_test("preview_uses_window_scheme", || {
        gtk4::init().expect("gtk init");
        let window = scheme_window(true);
        let area = gtk4::DrawingArea::new();
        window.window.set_child(Some(&area));
        window.present_and_settle();
        assert!(is_dark(&area));
        window.window.remove_css_class(DARK_CLASS);
        assert!(!is_dark(&area));
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn install_captures_the_window_weakly() {
    display_test("install_captures_the_window_weakly", || {
        gtk4::init().expect("gtk init");
        let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let weak = widget.downgrade();
        install(&widget, &DrawnValues::DEFAULT, SchemeChoice::System);
        drop(widget);
        for _ in 0..10 {
            let _ = gtk4::glib::MainContext::default().iteration(false);
        }
        assert!(
            weak.upgrade().is_none(),
            "install must not leak a strong reference to the window"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn install_follows_the_scheme_the_user_chose() {
    display_test("install_follows_the_scheme_the_user_chose", || {
        gtk4::init().expect("gtk init");
        let widget = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        install(&widget, &DrawnValues::DEFAULT, SchemeChoice::Dark);
        assert!(widget.has_css_class(DARK_CLASS));
        tessera_ui::plugin::notify_scheme(SchemeChoice::Light);
        assert!(!widget.has_css_class(DARK_CLASS));
        tessera_ui::plugin::notify_scheme(SchemeChoice::Dark);
        assert!(widget.has_css_class(DARK_CLASS));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn sidebar_rows_distinguish_rest_hover_and_selected_without_accent_bar() {
    display_test(
        "sidebar_rows_distinguish_rest_hover_and_selected_without_accent_bar",
        || {
            let make_row = |title: &str| {
                let row = gtk4::ListBoxRow::new();
                row.set_size_request(stand_in::NAV_ROW.0, stand_in::NAV_ROW.1);
                let inner = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
                let icon = gtk4::Image::from_icon_name("preferences-system-symbolic");
                let label = gtk4::Label::new(Some(title));
                inner.append(&icon);
                inner.append(&label);
                row.set_child(Some(&inner));
                (row, icon, label)
            };

            for (dark, theme_css) in [(false, THEME_COLORS), (true, DARK_THEME_COLORS)] {
                let _guard = default_guard(Some(theme_css));
                let win = scheme_window(dark);

                let sidebar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                sidebar.add_css_class("tessera-sidebar");
                let list = gtk4::ListBox::new();
                list.add_css_class("navigation-sidebar");
                list.set_selection_mode(gtk4::SelectionMode::Single);

                let (rest_row, rest_icon, rest_label) = make_row("Rest");
                let (hover_row, _, _) = make_row("Hover");
                let (selected_row, selected_icon, selected_label) = make_row("Selected");

                list.append(&rest_row);
                list.append(&hover_row);
                list.append(&selected_row);
                let off_focus = gtk4::Button::with_label("Other");
                sidebar.append(&list);
                sidebar.append(&off_focus);
                win.window.set_child(Some(&sidebar));
                hover_row.set_state_flags(gtk4::StateFlags::PRELIGHT, false);
                list.select_row(Some(&selected_row));
                win.present_and_settle();
                off_focus.grab_focus();
                settle_frames();

                let window_ink = win.window.color();
                assert!(
                    rest_icon.color().alpha() < rest_label.color().alpha(),
                    "sidebar row icon must stay muted relative to row text (dark={dark})"
                );
                assert!(
                    selected_icon.color().alpha() < selected_label.color().alpha(),
                    "selected row icon must stay muted relative to selected text (dark={dark})"
                );
                assert!(
                    (rest_label.color().alpha() - window_ink.alpha()).abs() < 0.05,
                    "row text must stay full ink (dark={dark})"
                );

                let (rest_bytes, rw, rh) = paint_widget(&win.window, &rest_row);
                let (hover_bytes, hw, hh) = paint_widget(&win.window, &hover_row);
                let (sel_bytes, sw, sh) = paint_widget(&win.window, &selected_row);

                let rest_bg = pixel_bgra(&rest_bytes, rw, rw - 6, rh / 2);
                let hover_bg = pixel_bgra(&hover_bytes, hw, hw - 6, hh / 2);
                let sel_bg = pixel_bgra(&sel_bytes, sw, sw - 6, sh / 2);

                assert_eq!(
                    rest_bg[3],
                    0,
                    "row at rest must be transparent (dark={dark}, flags={:?}, rest={rest_bg:?}, hover={hover_bg:?}, sel={sel_bg:?})",
                    rest_row.state_flags()
                );
                assert!(
                    hover_bg[3] > rest_bg[3],
                    "hovered row alpha ({}) must exceed rest ({}) (dark={dark})",
                    hover_bg[3],
                    rest_bg[3]
                );
                assert!(
                    sel_bg[3] > hover_bg[3],
                    "selected row alpha ({}) must exceed hover ({}) (dark={dark})",
                    sel_bg[3],
                    hover_bg[3]
                );

                let left_edge = pixel_bgra(&sel_bytes, sw, 1, sh / 2);
                // An accent bar is opaque; the edge pixel of the glyph's halo or the row's
                // antialiased fill moves a channel by a few steps at most.
                assert!(
                    left_edge
                        .iter()
                        .zip(sel_bg)
                        .all(|(edge, fill)| edge.abs_diff(fill) <= 8),
                    "selected row must have no left accent bar (dark={dark}): edge {left_edge:?} fill {sel_bg:?}"
                );
            }

            // Under system accent, plain custom row tint rules do not apply.
            let _guard = default_guard(Some(THEME_COLORS));
            let hover_pixel = |adw: bool| {
                let win = TestWindow::new(&[WINDOW_CLASS]);
                if adw {
                    use_system_accent(&win.window);
                }
                let sidebar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                sidebar.add_css_class("tessera-sidebar");
                let list = gtk4::ListBox::new();
                list.add_css_class("navigation-sidebar");
                let (row, _, _) = make_row(if adw { "Adw" } else { "Plain" });
                list.append(&row);
                sidebar.append(&list);
                win.window.set_child(Some(&sidebar));
                win.present_and_settle();
                row.set_state_flags(gtk4::StateFlags::PRELIGHT, false);
                settle();
                let (bytes, w, h) = paint_widget(&win.window, &row);
                pixel_bgra(&bytes, w, w - 6, h / 2)
            };
            let adw_hover = hover_pixel(true);
            let plain_hover = hover_pixel(false);

            assert_ne!(
                adw_hover, plain_hover,
                "system-accent hover must differ from plain custom hover tint"
            );
        },
    );
}

/// Greybird-dark ships only a GTK 3 stylesheet: GTK 4 falls back to its built-in theme while
/// the name says dark. The window that takes the dark scheme from the name must get GTK's dark
/// variant too, or the theme's light-scheme ink lands on the dark surfaces.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dark_named_theme_without_a_gtk4_stylesheet_draws_light_ink_on_dark() {
    display_test(
        "a_dark_named_theme_without_a_gtk4_stylesheet_draws_light_ink_on_dark",
        || {
            gtk4::init().expect("gtk init");
            let settings = gtk4::Settings::default().expect("settings");
            let theme = settings.gtk_theme_name();
            let win = TestWindow::new(&[]);
            let label = gtk4::Label::new(Some("Ink"));
            win.window.set_child(Some(&label));
            install(&win.window, &DrawnValues::DEFAULT, SchemeChoice::System);
            win.present_and_settle();
            // An XFCE session: no portal answers the colour scheme (1 is "no preference"). Set
            // after the window settles, so a portal of the test host has already answered.
            if let Some(property) = settings.find_property(COLOR_SCHEME) {
                let value = gtk4::glib::EnumClass::with_type(property.value_type())
                    .and_then(|class| class.to_value(1))
                    .expect("enum value");
                settings.set_property_from_value(COLOR_SCHEME, &value);
            } else {
                settings.set_gtk_application_prefer_dark_theme(false);
            }
            settings.set_gtk_theme_name(Some("TesseraGtk3Only-dark"));
            settle_frames();
            let dark = is_dark(&label);
            let ink = rgba_f64(label.color());
            let (bytes, w, h) = paint_widget(&win.window, &win.window);
            let surface = rgb_f64(pixel_rgb(&bytes, w, w / 2, h / 6));
            settings.set_gtk_theme_name(theme.as_deref());
            settle();
            assert!(
                dark,
                "a theme named dark puts the window in the dark scheme (GTK_THEME={:?}, color_scheme={:?})",
                std::env::var("GTK_THEME").ok(),
                color_scheme(&settings)
            );
            assert!(
                tessera_ui::wcag::contrast_ratio(ink, [0.0; 3])
                    > tessera_ui::wcag::contrast_ratio(ink, [255.0; 3]),
                "GTK must draw the dark variant: the ink {ink:?} is the light scheme's"
            );
            let ratio = tessera_ui::wcag::contrast_ratio(ink, surface);
            assert!(
                ratio >= 4.5,
                "ink {ink:?} on surface {surface:?} reads {ratio:.2}:1, below 4.5:1"
            );
        },
    );
}

/// The high-contrast themes of GTK: the text of the Xfce window keeps 7:1 on each ground it
/// stands on, and the window takes the scheme the theme draws, also while it is open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn text_keeps_seven_to_one_on_its_ground_in_both_high_contrast_themes() {
    display_test(
        "text_keeps_seven_to_one_on_its_ground_in_both_high_contrast_themes",
        || {
            gtk4::init().expect("gtk init");
            let settings = gtk4::Settings::default().expect("settings");
            let theme = settings.gtk_theme_name();
            let _style = default_guard(None);
            let win = TestWindow::new(&[WINDOW_CLASS, XFCE_CLASS]);
            let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            win.window.set_child(Some(&page));
            let grounds = [None, Some("tessera-sidebar"), Some("tessera-fold-card")].map(|class| {
                let ground = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                ground.set_size_request(stand_in::NAV_ROW.0, stand_in::NAV_ROW.1 * 2);
                if let Some(class) = class {
                    ground.add_css_class(class);
                }
                let texts = [None, Some(SECONDARY_CLASS)].map(|class| {
                    let label = gtk4::Label::new(Some("Ink"));
                    if let Some(class) = class {
                        label.add_css_class(class);
                    }
                    ground.append(&label);
                    label
                });
                page.append(&ground);
                (class.unwrap_or("window"), ground, texts)
            });
            install(&win.window, &DrawnValues::DEFAULT, SchemeChoice::System);
            win.present_and_settle();
            // No portal answers the scheme in an Xfce session.
            if let Some(property) = settings.find_property(COLOR_SCHEME) {
                let value = gtk4::glib::EnumClass::with_type(property.value_type())
                    .and_then(|class| class.to_value(1))
                    .expect("enum value");
                settings.set_property_from_value(COLOR_SCHEME, &value);
            }

            let mut schemes = Vec::new();
            let mut weak = Vec::new();
            for name in ["HighContrast", "HighContrastInverse"] {
                settings.set_gtk_theme_name(Some(name));
                settle_frames();
                schemes.push((name, is_dark(&page)));
                let (bytes, width, _) = paint_widget(&win.window, &win.window);
                for (ground_name, ground, texts) in &grounds {
                    let corner = ground
                        .compute_point(&win.window, &gtk4::graphene::Point::new(4.0, 4.0))
                        .expect("the ground is in the window");
                    let surface = rgb_f64(pixel_rgb(
                        &bytes,
                        width,
                        corner.x() as usize,
                        corner.y() as usize,
                    ));
                    for (text, label) in ["body", "secondary"].iter().zip(texts) {
                        let color = label.color();
                        let alpha = f64::from(color.alpha()) * label.opacity();
                        let ink = rgba_f64(color);
                        let seen: [f64; 3] = std::array::from_fn(|channel| {
                            ink[channel] * alpha + surface[channel] * (1.0 - alpha)
                        });
                        let ratio = tessera_ui::wcag::contrast_ratio(seen, surface);
                        println!(
                            "{name} {ground_name} {text}: {ratio:.2}:1, {seen:?} on {surface:?}"
                        );
                        if ratio < 7.0 {
                            weak.push(format!("{name} {ground_name} {text} {ratio:.2}:1"));
                        }
                    }
                }
            }
            settings.set_gtk_theme_name(theme.as_deref());
            settle();
            assert_eq!(
                (schemes, weak),
                (
                    vec![("HighContrast", false), ("HighContrastInverse", true)],
                    Vec::new()
                ),
                "the scheme of each theme, and the text below 7:1"
            );
        },
    );
}

/// Light or Dark chosen in Tessera against the theme of the desktop: secondary text keeps 4.5:1 on
/// each ground, on Xfce and in plain GTK, and the icon of a level keeps 3:1.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn secondary_text_reads_in_the_scheme_that_the_theme_does_not_draw() {
    display_test(
        "secondary_text_reads_in_the_scheme_that_the_theme_does_not_draw",
        || {
            gtk4::init().expect("gtk init");
            let settings = gtk4::Settings::default().expect("settings");
            let theme = settings.gtk_theme_name();
            let saved_settings = settings.clone();
            let _restore = std::mem::DropGuard::new((), move |()| {
                tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(false);
                saved_settings.set_gtk_theme_name(theme.as_deref());
                settle();
            });
            let mut weak = Vec::new();
            for (look, classes) in [
                ("plain", &[WINDOW_CLASS][..]),
                ("xfce", &[WINDOW_CLASS, XFCE_CLASS][..]),
            ] {
                for (name, choice, high) in [
                    "Greybird",
                    "Greybird-dark",
                    "Adwaita",
                    "Adwaita-dark",
                    "HighContrast",
                    "HighContrastInverse",
                ]
                .into_iter()
                .flat_map(|name| {
                    [
                        SchemeChoice::System,
                        SchemeChoice::Light,
                        SchemeChoice::Dark,
                    ]
                    .map(move |choice| (name, choice))
                })
                .flat_map(|(name, choice)| [false, true].map(move |high| (name, choice, high)))
                {
                    let win = TestWindow::new(classes);
                    let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    win.window.set_child(Some(&page));
                    let grounds = [
                        &[][..],
                        &["tessera-sidebar"],
                        &["tessera-area-selected"],
                        &[CARD_CLASS],
                        &["tessera-banner"],
                        &[CARD_CLASS, "tessera-health-card", "tessera-level-warning"],
                        &[CARD_CLASS, "tessera-health-card", "tessera-level-success"],
                        &[CARD_CLASS, "tessera-health-card", "tessera-level-failure"],
                        &["tessera-banner", "tessera-banner-info"],
                        &["tessera-banner", "tessera-banner-success"],
                        &["tessera-banner", "tessera-banner-warning"],
                        &["tessera-banner", "tessera-drawn-failure"],
                    ]
                    .map(|classes| {
                        let ground = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                        ground.set_css_classes(classes);
                        let primary = gtk4::Label::new(Some("Text"));
                        let label = gtk4::Label::new(Some("Ink"));
                        let refused = gtk4::Image::from_icon_name("dialog-error-symbolic");
                        refused.add_css_class("error");
                        let icon = gtk4::Image::from_icon_name("dialog-warning-symbolic");
                        icon.add_css_class("tessera-notice-icon");
                        icon.set_halign(gtk4::Align::Start);
                        // The band of a level has its own ink for its text.
                        if !classes.contains(&"tessera-banner") || classes.len() == 1 {
                            label.add_css_class(SECONDARY_CLASS);
                        }
                        label.set_halign(gtk4::Align::Start);
                        ground.append(&primary);
                        ground.append(&label);
                        ground.append(&icon);
                        ground.append(&refused);
                        page.append(&ground);
                        (classes, ground, primary, label, icon, refused)
                    });
                    install(&win.window, &DrawnValues::DEFAULT, choice);
                    win.present_and_settle();
                    // No portal answers the scheme in an Xfce session.
                    if let Some(property) = settings.find_property(COLOR_SCHEME) {
                        let value = gtk4::glib::EnumClass::with_type(property.value_type())
                            .and_then(|class| class.to_value(1))
                            .expect("enum value");
                        settings.set_property_from_value(COLOR_SCHEME, &value);
                    }
                    settings.set_gtk_theme_name(Some(name));
                    tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(high);
                    settle_frames();
                    if choice != SchemeChoice::System {
                        assert_eq!(
                            is_dark(&page),
                            choice == SchemeChoice::Dark,
                            "{look} {name}"
                        );
                    }
                    let (bytes, width, _) = paint_widget(&win.window, &win.window);
                    for (classes, ground, primary, label, icon, refused) in &grounds {
                        let free = gtk4::graphene::Point::new(
                            ground.width() as f32 - 8.0,
                            ground.height() as f32 / 2.0,
                        );
                        let free = ground
                            .compute_point(&win.window, &free)
                            .expect("the ground is in the window");
                        let surface = rgb_f64(pixel_rgb(
                            &bytes,
                            width,
                            free.x() as usize,
                            free.y() as usize,
                        ));
                        let wanted = if high || name.starts_with("HighContrast") {
                            7.0
                        } else {
                            4.5
                        };
                        let mut parts = vec![
                            ("text", rgba_f64(primary.color()), wanted),
                            ("secondary", rgba_f64(label.color()), wanted),
                        ];
                        if classes.len() <= 1 {
                            parts.push(("refused icon", rgba_f64(refused.color()), 3.0));
                        }
                        if classes.len() > 1 {
                            parts.push(("icon", rgba_f64(icon.color()), 3.0));
                        }
                        for (part, ink, wanted) in parts {
                            let ratio = tessera_ui::wcag::contrast_ratio(ink, surface);
                            println!(
                                "{look} {name} {choice:?} high={high} {classes:?} {part}: {ratio:.2}:1, {ink:?} on {surface:?}"
                            );
                            if ratio < wanted {
                                weak.push(format!("{look} {name} {choice:?} high={high} {classes:?} {part} {ratio:.2}:1"));
                            }
                        }
                    }
                }
            }
            assert!(
                weak.is_empty(),
                "text or icon contrast below its limit: {weak:#?}"
            );
        },
    );
}
