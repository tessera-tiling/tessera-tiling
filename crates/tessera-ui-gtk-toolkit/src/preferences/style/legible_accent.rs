// SPDX-License-Identifier: GPL-3.0-or-later
//! The accent on the GTK display, kept legible: the accent variables and the rules that ring, tint
//! and fill with the accent take the system accent the window resolves, moved by
//! [`tessera_ui::accent::painted_accent`] to 3:1 on the core's surfaces of each scheme
//! (the stock GTK blue measured 2.78:1). An accent that already holds it is painted as it is.

use std::cell::RefCell;

use gtk4::prelude::*;
use tessera_ui::EnvironmentAppearance;
#[cfg(test)]
use tessera_ui::accent::to_hex;
use tessera_ui::accent::{AccentPaint, raw_accent_in_force};
use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
use tessera_ui_tables::gtk::DARK_CLASS;

use super::{SYSTEM_ACCENT_CLASS, WINDOW_CLASS};

thread_local! {
    /// The provider holding the rules, and the last window that asked for them: its theme names
    /// the accent until the core knows one.
    static STATE: RefCell<(Option<gtk4::CssProvider>, gtk4::glib::WeakRef<gtk4::Widget>)> =
        RefCell::new((None, gtk4::glib::WeakRef::new()));
}

pub(super) fn card(dark: bool) -> [u8; 3] {
    theme(Color::Card, dark)
}

pub(super) fn preference_paint(accent: [u8; 3], dark: bool) -> AccentPaint {
    AccentPaint::in_preferences(
        accent,
        dark,
        theme(Color::WindowBackground, dark),
        card(dark),
        theme(Color::Sidebar, dark),
    )
}

fn theme(role: Color, dark: bool) -> [u8; 3] {
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let c = super::GtkThemePalette.color(role, scheme);
    [c.red, c.green, c.blue]
}

/// Every ground a secondary label is painted on in the preferences window: the window, a card,
/// the sidebar, a field, a surface and an inset.
fn secondary_grounds(dark: bool) -> [[u8; 3]; 6] {
    [
        theme(Color::WindowBackground, dark),
        theme(Color::Card, dark),
        theme(Color::Sidebar, dark),
        theme(Color::Field, dark),
        theme(Color::Surface, dark),
        theme(Color::Inset, dark),
    ]
}

pub(super) fn label_rules(w: &str, accent: [u8; 3], paint: AccentPaint) -> String {
    tessera_ui_tables::gtk::accent_rules::label_rules(w, accent, paint)
}

pub(super) fn preference_rules(
    w: &str,
    paint: AccentPaint,
    text: [u8; 3],
    muted: [u8; 3],
    high: bool,
    grounds: &[[u8; 3]],
) -> String {
    tessera_ui_tables::gtk::accent_rules::preference_rules(
        w,
        &super::level_selector(),
        paint,
        text,
        muted,
        high,
        grounds,
    )
}
/// User-accent permission colors share the same computed pair as system-accent colors.
pub(super) fn user_preference_rules(w: &str, paint: AccentPaint, dark: bool) -> String {
    preference_rules(
        w,
        paint,
        theme(Color::Text, dark),
        theme(Color::SecondaryText, dark),
        super::GtkEnvironmentAppearance.prefers_high_contrast(),
        &secondary_grounds(dark),
    )
}

fn scheme_rules(scope: &str, raw: [u8; 3], dark: bool) -> String {
    let paint = preference_paint(raw, dark);
    let accent = paint.control_mark();
    let plain = tessera_ui_tables::gtk::accent_focus_selection_rules(
        &format!("window.{WINDOW_CLASS}{scope}"),
        SYSTEM_ACCENT_CLASS,
        paint.text(),
        accent,
    );
    let scope_window = format!("window.{WINDOW_CLASS}{scope}");
    let labels = label_rules(&scope_window, accent, paint)
        + &preference_rules(
            &scope_window,
            paint,
            theme(Color::Text, dark),
            theme(Color::SecondaryText, dark),
            super::GtkEnvironmentAppearance.prefers_high_contrast(),
            &secondary_grounds(dark),
        );
    let w = format!("window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS}{scope}");
    labels
        + &plain
        + &tessera_ui_tables::gtk::accent_sidebar_focus_rules(&w, accent)
        + &tessera_ui_tables::gtk::accent_rules::control_rules(
            &w,
            SYSTEM_ACCENT_CLASS,
            paint,
            false,
            dark,
        )
}

/// The stylesheet of `system`, the accent the window resolves, legible in both schemes.
pub(crate) fn rules(system: [u8; 3]) -> String {
    rules_of(system, system)
}

/// The stylesheet that paints `light` in the light scheme and `dark` in the dark one.
fn rules_of(light: [u8; 3], dark: [u8; 3]) -> String {
    // The dark scope comes last, so its extra class wins where both apply.
    scheme_rules("", light, false) + &scheme_rules(&format!(".{DARK_CLASS}"), dark, true)
}

/// The stylesheet of the accent in force the core resolved ([`accent_in_force`]); before the
/// core knows one, the accent the theme of `widget` names.
fn rules_in_force(widget: Option<&gtk4::Widget>) -> Option<String> {
    if super::GtkEnvironmentAppearance.prefers_high_contrast() {
        return None;
    }
    if let (Some(light), Some(dark)) = (raw_accent_in_force(false), raw_accent_in_force(true)) {
        return Some(rules_of(light, dark));
    }
    widget.map(|widget| {
        rules(
            theme_accent(widget)
                .unwrap_or_else(|| theme(Color::Accent, super::scheme::is_dark(widget))),
        )
    })
}

/// The accent the widget resolves from Adwaita or a plain GTK theme.
fn theme_accent(widget: &gtk4::Widget) -> Option<[u8; 3]> {
    #[allow(deprecated)]
    let context = widget.style_context();
    #[allow(deprecated)]
    let rgba = context
        .lookup_color("accent_bg_color")
        .or_else(|| context.lookup_color("theme_selected_bg_color"))
        .or_else(|| context.lookup_color("accent_color"))?;
    Some(crate::platform::rgba_bytes(&rgba))
}

/// Loads the rules of the accent in force into the display's provider, made on first use.
pub(super) fn sync() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    STATE.with_borrow_mut(|(provider, widget)| {
        let css = rules_in_force(widget.upgrade().as_ref()).unwrap_or_default();
        let provider = provider.get_or_insert_with(|| {
            let provider = gtk4::CssProvider::new();
            // Above the stylesheet of the window (`scheme::install`, APPLICATION + 1), whose
            // rules of the same specificity paint the system accent.
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
            );
            provider
        });
        provider.load_from_string(&css);
    });
}

/// Loads the legible accent of `widget` into the display's provider and keeps it in step with
/// the accent in force: the core runs the accent listeners after every change it resolves.
pub fn install(widget: &impl IsA<gtk4::Widget>) {
    thread_local! {
        static LISTENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    STATE.with_borrow_mut(|(_, kept)| *kept = widget.upcast_ref::<gtk4::Widget>().downgrade());
    if !LISTENING.with(|listening| listening.replace(true)) {
        tessera_ui::plugin::connect_accent_changed(|_| sync());
    }
    sync();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adwaita_matching_rules_equal_beta_for_system_accent() {
        let raw = [53, 132, 228];
        for dark in [false, true] {
            let scope = if dark { ".tessera-dark" } else { "" };
            let paint = preference_paint(raw, dark);
            let accent = paint.control_mark();
            let a = to_hex(accent);
            let scope_window = format!("window.{WINDOW_CLASS}{scope}");
            let labels = label_rules(&scope_window, accent, paint)
                + &preference_rules(
                    &scope_window,
                    paint,
                    theme(Color::Text, dark),
                    theme(Color::SecondaryText, dark),
                    super::super::GtkEnvironmentAppearance.prefers_high_contrast(),
                    &secondary_grounds(dark),
                );
            let w = format!("window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS}{scope}");
            let expected = format!(
                "{labels}\n{w} .tessera-sidebar .navigation-sidebar row:focus-visible, {w} .tessera-sidebar .navigation-results button:focus-visible {{ outline: {} solid {a}; outline-offset: -{}; }}\n{w} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {} {a}; }}\n{w} switch:checked {{ background-color: {a}; }}\n{w} scale > trough > highlight, {w} scale > trough > slider {{ background-color: {a}; border-color: {a}; }}\n",
                tessera_ui_tables::gtk::chrome::OUTLINE_WIDTH,
                tessera_ui_tables::gtk::chrome::OUTLINE_WIDTH,
                tessera_ui_tables::gtk::chrome::RING_OUTLINE
            );
            let actual = scheme_rules(scope, raw, dark);
            let eligible = |css: &str| {
                css.lines()
                    .map(str::trim)
                    .filter(|line| {
                        !line.is_empty()
                            && !line
                                .split_once('{')
                                .map_or(*line, |(selectors, _)| selectors)
                                .split(',')
                                .all(|selector| selector.contains(":not(.tessera-adw)"))
                    })
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            assert_eq!(eligible(&actual), eligible(&expected));
        }
    }

    fn check(css: &str, paint: AccentPaint) {
        let (fill, ink) = paint.action(true);
        let (tint, tag) = paint.tag();
        assert!(css.contains(&format!(
            "--accent-bg-color: {}; --accent-fg-color: {}",
            to_hex(fill),
            to_hex(ink)
        )));
        let action = "button.suggested-action:not(:disabled) { background-image: none;";
        assert!(css.contains(&format!(
            "{action} background-color: {}; color: {}",
            to_hex(fill),
            to_hex(ink)
        )));
        assert!(css.contains(&format!(
            ".tessera-tag-brand {{ background-color: {}; color: {}",
            to_hex(tint),
            to_hex(tag)
        )));
        assert!(css.contains(&format!(
            "button.link label {{ color: {}",
            to_hex(paint.text())
        )));
    }

    #[test]
    fn accent_system_and_free_colours_reach_both_gtk_looks() {
        let blue = [53, 132, 228];
        for dark in [false, true] {
            check(&rules(blue), preference_paint(blue, dark));
            tessera_ui_test_support::conformance::assert_accent_paint(
                dark,
                card(dark),
                |expected| {
                    let css = super::super::user_accent::rules();
                    let scope = if dark {
                        format!(".{DARK_CLASS} {{ --accent-color")
                    } else {
                        format!(".{WINDOW_CLASS} {{ --accent-color")
                    };
                    let (_, rules) = css.split_once(&scope).unwrap();
                    let pick = tessera_ui::accent::user_accent().unwrap();
                    check(rules, preference_paint(pick, dark));
                    let (_, value) = rules.split_once("--accent-bg-color: ").unwrap();
                    let fill = tessera_ui::accent::parse_hex_rgb(value.split_once(';').unwrap().0)
                        .unwrap();
                    assert_eq!(fill, expected.action(true).0);
                    fill
                },
            );
        }
    }

    #[test]
    fn accent_custom_theme_ground_reaches_the_tag_and_link() {
        let ground = [217, 227, 237];
        let accent = [53, 132, 228];
        check(
            &label_rules("window", accent, AccentPaint::new(accent, false, ground)),
            AccentPaint::new(accent, false, ground),
        );
    }

    #[test]
    fn permission_and_secondary_paint() {
        for dark in [false, true] {
            let accent = [230, 97, 0];
            let ground = Color::Card.srgb(dark);
            let paint = AccentPaint::new(accent, dark, ground);
            let text = Color::Text.srgb(dark);
            for high in [false, true] {
                super::super::contrast::set_provider_high_contrast(high);
                let grounds = secondary_grounds(dark);
                let css = scheme_rules("", accent, dark);
                let read = |selector: &str, property: &str| {
                    let rule = css
                        .split_once(selector)
                        .unwrap()
                        .1
                        .split_once('}')
                        .unwrap()
                        .0;
                    let value = rule
                        .split_once(property)
                        .unwrap()
                        .1
                        .split_once(';')
                        .unwrap()
                        .0;
                    tessera_ui::accent::parse_hex_rgb(value.trim()).unwrap()
                };
                tessera_ui_test_support::conformance::assert_permission_paint(
                    paint,
                    text,
                    high,
                    read("label.tessera-secondary", "color:"),
                    &grounds,
                    |chosen| {
                        let selector = if chosen {
                            "button.permission-level:checked {"
                        } else {
                            "button.permission-level:not(:checked) {"
                        };
                        (
                            read(selector, "background-color:"),
                            read(selector, "; color:"),
                        )
                    },
                );
            }
        }
    }
}
