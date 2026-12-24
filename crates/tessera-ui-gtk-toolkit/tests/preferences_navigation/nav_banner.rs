// SPDX-License-Identifier: GPL-3.0-or-later
//! The bands of the plain preferences window across a live theme change.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::AA_NORMAL_TEXT_RATIO;
use tessera_ui_gtk_toolkit::preferences::style::scheme::{
    COLOR_SCHEME, fallback_theme_colors, is_dark,
};
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::gtk::badge_contrast::{
    painted_badge_contrast, painted_pill_colors,
};

use crate::support::{self, OpenPreferences};

fn themes(look: Rc<dyn GtkLook>, id: &str, mut check: impl FnMut(&gtk4::ApplicationWindow, bool)) {
    support::light_theme_named("Greybird");
    let open = OpenPreferences::builder(look).id(id).open();
    let settings = gtk4::Settings::default().expect("GTK settings");
    support::settle_layout();
    // An Xfce session: no portal answers the colour scheme (1 is "no preference"). Set after the
    // window settles, so a portal of the test session has already answered.
    if let Some(property) = settings.find_property(COLOR_SCHEME) {
        let value = gtk4::glib::EnumClass::with_type(property.value_type())
            .and_then(|class| class.to_value(1))
            .expect("enum value");
        settings.set_property_from_value(COLOR_SCHEME, &value);
    }
    for dark in [false, true, false] {
        settings.set_gtk_theme_name(Some(if dark { "Greybird-dark" } else { "Greybird" }));
        support::settle_layout();
        assert_eq!(is_dark(&open.window), dark, "{id}");
        check(&open.window, dark);
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn banner_text_holds_aa_on_the_painted_fill() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let mut low = Vec::new();
        let looks: [(&str, Rc<dyn GtkLook>); 2] = [
            ("plain_banner", Rc::new(PlainLook)),
            ("xfce_banner", Rc::new(PlainLook::xfce())),
        ];
        for (id, look) in looks {
            themes(look, id, |window, dark| {
                // Mirror banner_strip's boxes so that both the title and the lines below it
                // get their real selectors, including the more specific nested label rule.
                let bands = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                let mut labels = Vec::new();
                for class in [
                    "tessera-drawn-failure",
                    "tessera-banner-warning",
                    "tessera-banner-info",
                    "tessera-banner-success",
                ] {
                    let band = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                    band.add_css_class("tessera-banner");
                    band.add_css_class(class);
                    let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    body.set_hexpand(true);
                    let title = gtk4::Label::new(Some("Settings"));
                    title.add_css_class("tessera-banner-title");
                    body.append(&title);
                    let lines = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    let note = gtk4::Label::new(Some("Change not saved"));
                    lines.append(&note);
                    body.append(&lines);
                    band.append(&body);
                    bands.append(&band);
                    labels.extend([(class, title), (class, note)]);
                }
                window.set_child(Some(&bands));
                support::settle_layout();
                for (class, label) in labels {
                    let ratio = painted_badge_contrast(window.upcast_ref(), &label);
                    if ratio < AA_NORMAL_TEXT_RATIO {
                        low.push(format!(
                            "{id} dark={dark} {class} {} {ratio:.2}:1",
                            label.text()
                        ));
                    }
                }
            });
        }
        assert!(low.is_empty(), "below 4.5:1: {low:?}");
    });
}

/// The reason of a refusal and the note of a shortcut conflict are labels of the class `error`:
/// on the window, in a card and in the row of a shortcut.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn failure_text_holds_aa_on_the_painted_fill() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let mut low = Vec::new();
        let looks: [(&str, Rc<dyn GtkLook>); 2] = [
            ("plain_failure_text", Rc::new(PlainLook)),
            ("xfce_failure_text", Rc::new(PlainLook::xfce())),
        ];
        for (id, look) in looks {
            themes(look, id, |window, dark| {
                let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                let mut labels = Vec::new();
                for classes in [
                    &[][..],
                    &["tessera-drawn-card"],
                    &["tessera-drawn-card", "tessera-shortcut-row"],
                ] {
                    let ground = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    ground.set_css_classes(classes);
                    let text = gtk4::Label::new(Some("This shortcut is taken"));
                    text.add_css_class("error");
                    ground.append(&text);
                    page.append(&ground);
                    labels.push((classes, text));
                }
                window.set_child(Some(&page));
                support::settle_layout();
                for (classes, label) in labels {
                    let ratio = painted_badge_contrast(window.upcast_ref(), &label);
                    eprintln!("{id} dark={dark} {classes:?} {ratio:.2}:1");
                    if ratio < AA_NORMAL_TEXT_RATIO {
                        low.push(format!("{id} dark={dark} {classes:?} {ratio:.2}:1"));
                    }
                }
            });
        }
        assert!(low.is_empty(), "below 4.5:1: {low:?}");
    });
}

/// A refused field carries the class `error`, and the theme draws its text.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn refused_field_text_holds_aa_on_the_painted_fill() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        let mut low = Vec::new();
        let looks: [(&str, Rc<dyn GtkLook>); 2] = [
            ("plain_refused_field", Rc::new(PlainLook)),
            ("xfce_refused_field", Rc::new(PlainLook::xfce())),
        ];
        for (id, look) in looks {
            themes(look, id, |window, dark| {
                let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                let mut texts = Vec::new();
                for classes in [&[][..], &["tessera-drawn-card"]] {
                    let ground = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    ground.set_css_classes(classes);
                    let entry = gtk4::Entry::builder().text("refused").build();
                    let number = gtk4::SpinButton::with_range(0.0, 100.0, 1.0);
                    for field in [
                        entry.upcast_ref::<gtk4::Widget>(),
                        number.upcast_ref::<gtk4::Widget>(),
                    ] {
                        field.add_css_class("error");
                        ground.append(field);
                        let text = field.first_child().expect("the text of the field");
                        assert!(text.is::<gtk4::Text>(), "{text:?}");
                        texts.push((classes, field.css_name(), text));
                    }
                    page.append(&ground);
                }
                window.set_child(Some(&page));
                support::settle_layout();
                for (classes, name, text) in texts {
                    let colors = painted_pill_colors(window.upcast_ref(), &text);
                    let ratio = colors.ratio();
                    eprintln!("{id} dark={dark} {classes:?} {name} {ratio:.2}:1 {colors:?}");
                    if ratio < AA_NORMAL_TEXT_RATIO {
                        low.push(format!("{id} dark={dark} {classes:?} {name} {ratio:.2}:1"));
                    }
                }
            });
        }
        assert!(low.is_empty(), "below 4.5:1: {low:?}");
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn fallback_names_follow_the_window_scheme() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        themes(Rc::new(PlainLook::xfce()), "fallback_names", |_, dark| {
            // Inspect the fallback itself. A theme can shadow individual names in lookup_color.
            let css = fallback_theme_colors();
            assert!(css.contains("@define-color window_fg_color @theme_fg_color;"));
            let (fill, ink) = tessera_ui::accent::AccentPaint::new(
                Color::Accent.srgb(dark),
                dark,
                Color::Card.srgb(dark),
            )
            .action(true);
            for (name, rgb) in [
                ("accent_bg", fill),
                ("accent_fg", ink),
                ("theme_selected_fg", ink),
            ] {
                let hex = tessera_ui::accent::to_hex(rgb);
                assert!(css.contains(&format!("@define-color {name}_color {hex};")));
            }
            for (name, role) in [
                ("window_bg", Color::WindowBackground),
                ("view_bg", Color::Field),
                ("sidebar_bg", Color::Sidebar),
                ("card_bg", Color::Card),
                ("accent", Color::Focus),
                ("error", Color::Danger),
                ("warning", Color::Warning),
                ("success", Color::Success),
                ("destructive_fg", Color::OnDanger),
            ] {
                let [r, g, b] = role.srgb(dark);
                let expected = format!("@define-color {name}_color #{r:02x}{g:02x}{b:02x};");
                assert!(css.contains(&expected), "dark={dark}, missing {expected}");
            }
        });
    });
}
