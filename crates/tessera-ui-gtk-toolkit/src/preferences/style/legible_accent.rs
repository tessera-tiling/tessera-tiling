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

#[cfg(test)]
mod parity;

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
    let [window, text] = [Color::WindowBackground, Color::Text].map(|role| theme(role, dark));
    let sidebar = tessera_ui_tables::gtk::accent_rules::sidebar_ground(window, text, dark);
    AccentPaint::in_preferences(accent, dark, window, card(dark), sidebar)
}

pub(super) fn theme(role: Color, dark: bool) -> [u8; 3] {
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let c = super::GtkThemePalette.color(role, scheme);
    [c.red, c.green, c.blue]
}

fn secondary_grounds(dark: bool) -> [[u8; 3]; 6] {
    let [window, text] = [Color::WindowBackground, Color::Text].map(|role| theme(role, dark));
    tessera_ui_tables::gtk::accent_rules::secondary_grounds(window, card(dark), text, dark)
}

pub(super) fn label_rules(w: &str, accent: [u8; 3], paint: AccentPaint) -> String {
    tessera_ui_tables::gtk::accent_rules::label_rules(w, accent, paint)
}

/// The permission levels and the secondary labels, the same for the system and the user accent.
pub(super) fn preference_rules(w: &str, paint: AccentPaint, dark: bool) -> String {
    let text = theme(Color::Text, dark);
    let secondary = paint.secondary(
        theme(Color::SecondaryText, dark),
        super::GtkEnvironmentAppearance.prefers_high_contrast(),
        &secondary_grounds(dark),
    );
    let window = theme(Color::WindowBackground, dark);
    tessera_ui_tables::gtk::accent_rules::preference_rules(
        w,
        &super::level_selector(),
        paint,
        text,
        secondary,
        &tessera_ui_tables::gtk::accent_rules::level_grounds(window, card(dark), text, dark),
    )
}

fn scheme_rules(scope: &str, raw: [u8; 3], dark: bool) -> String {
    let paint = preference_paint(raw, dark);
    let accent = paint.control_mark();
    let focus = tessera_ui::toolkit::focus_ring::color(dark);
    let plain = tessera_ui_tables::gtk::accent_focus_selection_rules(
        &format!("window.{WINDOW_CLASS}{scope}"),
        SYSTEM_ACCENT_CLASS,
        focus,
        accent,
    );
    let scope_window = format!("window.{WINDOW_CLASS}{scope}");
    let labels =
        label_rules(&scope_window, accent, paint) + &preference_rules(&scope_window, paint, dark);
    let w = format!("window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS}{scope}");
    labels
        + &plain
        + &tessera_ui_tables::gtk::accent_sidebar_focus_rules(&w, focus)
        + &tessera_ui_tables::gtk::accent_rules::control_rules(
            &scope_window,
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
            crate::platform::theme_accent_of(widget)
                .unwrap_or_else(|| theme(Color::Accent, super::scheme::is_dark(widget))),
        )
    })
}

/// The marks on the surfaces of a theme that is against the scheme of the window. They hold with
/// more contrast too, which has no rules of the accent.
fn theme_mark_rules() -> String {
    [
        (format!(":not(.{DARK_CLASS})"), false),
        (format!(".{DARK_CLASS}"), true),
    ]
    .map(|(scope, dark)| {
        tessera_ui_tables::gtk::accent_rules::theme_mark_rules(
            &format!("window.{WINDOW_CLASS}:not(.{SYSTEM_ACCENT_CLASS}){scope}"),
            theme(Color::WindowBackground, dark),
            card(dark),
            theme(Color::Text, dark),
            dark,
        )
    })
    .concat()
}

/// Loads the rules of the accent in force into the display's provider, made on first use.
pub(super) fn sync() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    STATE.with_borrow_mut(|(provider, widget)| {
        let css =
            rules_in_force(widget.upgrade().as_ref()).unwrap_or_default() + &theme_mark_rules();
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
                let rule = |selector: &str| {
                    let (_, rule) = css.split_once(selector).unwrap();
                    rule.split_once('}').unwrap().0
                };
                let read = |selector: &str, property: &str| {
                    let value = rule(selector)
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
                        if chosen {
                            let selector = "button.permission-level:checked {";
                            (
                                read(selector, "background-color:"),
                                read(selector, "; color:"),
                            )
                        } else {
                            // The tray shows through a free level: only its ink is a value.
                            let selector = "button.permission-level:not(:checked) {";
                            assert!(rule(selector).contains("background-color: transparent;"));
                            (ground, read(selector, "; color:"))
                        }
                    },
                );
            }
        }
    }
}
