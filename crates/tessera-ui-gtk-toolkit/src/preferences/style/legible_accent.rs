// SPDX-License-Identifier: GPL-3.0-or-later
//! The accent on the GTK display, kept legible: the accent variables and the rules that ring, tint
//! and fill with the accent take the system accent the window resolves, moved by
//! [`tessera_ui::accent::painted_accent`] to 3:1 on the core's surfaces of each scheme
//! (the stock GTK blue measured 2.78:1). An accent that already holds it is painted as it is.

use std::cell::RefCell;

use gtk4::prelude::*;
use tessera_ui::accent::{accent_in_force, on_accent, painted_accent, to_hex};
use tessera_ui_tables::gtk::DARK_CLASS;
use tessera_ui_tables::gtk::chrome::{OUTLINE_WIDTH, RING_OUTLINE};

use super::{SYSTEM_ACCENT_CLASS, WASH, WINDOW_CLASS};

thread_local! {
    /// The provider holding the rules, and the last window that asked for them: its theme names
    /// the accent until the core knows one.
    static STATE: RefCell<(Option<gtk4::CssProvider>, gtk4::glib::WeakRef<gtk4::Widget>)> =
        RefCell::new((None, gtk4::glib::WeakRef::new()));
}

/// The rules of one scheme, for the windows that follow the system accent only (a plain window
/// keeps the brand): `scope` is empty for light, the dark class for dark.
fn scheme_rules(scope: &str, accent: [u8; 3]) -> String {
    let (a, on) = (to_hex(accent), to_hex(on_accent(accent)));
    let w = format!("window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS}{scope}");
    format!(
        "\
{w} {{ --accent-color: {a}; --accent-bg-color: {a}; --accent-fg-color: {on}; }}
{w} .tessera-sidebar .navigation-sidebar row:focus-visible, \
{w} .tessera-sidebar .navigation-results button:focus-visible \
{{ outline: {OUTLINE_WIDTH} solid {a}; outline-offset: -{OUTLINE_WIDTH}; }}
{w} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {RING_OUTLINE} {a}; }}
{w} switch:checked {{ background-color: {a}; }}
{w} scale > trough > highlight, {w} scale > trough > slider {{ background-color: {a}; border-color: {a}; }}
{w} button.tessera-add-row, {w} button.tessera-add-row label, {w} button.tessera-add-row image \
{{ color: {a}; }}
{w} .tessera-pill-effect, {w} .tessera-tag-brand {{ background-color: alpha({a}, {WASH}); }}
{w} .tessera-pill-effect, {w} .tessera-pill-brand, {w} .tessera-pill-here, {w} .tessera-tag-brand \
{{ color: {a}; border-color: {a}; }}
"
    )
}

/// The stylesheet of `system`, the accent the window resolves, legible in both schemes.
pub(crate) fn rules(system: [u8; 3]) -> String {
    rules_of(painted_accent(system, false), painted_accent(system, true))
}

/// The stylesheet that paints `light` in the light scheme and `dark` in the dark one.
fn rules_of(light: [u8; 3], dark: [u8; 3]) -> String {
    // The dark scope comes last, so its extra class wins where both apply.
    scheme_rules("", light) + &scheme_rules(&format!(".{DARK_CLASS}"), dark)
}

/// The stylesheet of the accent in force the core resolved ([`accent_in_force`]); before the
/// core knows one, the accent the theme of `widget` names.
fn rules_in_force(widget: Option<&gtk4::Widget>) -> Option<String> {
    if let (Some(light), Some(dark)) = (accent_in_force(false), accent_in_force(true)) {
        return Some(rules_of(light, dark));
    }
    widget.and_then(theme_accent).map(rules)
}

/// The accent `widget` resolves from its theme (`accent_bg_color`, else `accent_color`).
fn theme_accent(widget: &gtk4::Widget) -> Option<[u8; 3]> {
    #[allow(deprecated)]
    let context = widget.style_context();
    #[allow(deprecated)]
    let rgba = context
        .lookup_color("accent_bg_color")
        .or_else(|| context.lookup_color("accent_color"))?;
    Some(crate::platform::rgba_bytes(&rgba))
}

/// Loads the rules of the accent in force into the display's provider, made on first use.
fn sync() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    STATE.with_borrow_mut(|(provider, widget)| {
        let Some(css) = rules_in_force(widget.upgrade().as_ref()) else {
            return;
        };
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
    use tessera_ui::accent::AccentPaint;

    fn check(css: &str, paint: AccentPaint) {
        let (fill, ink) = paint.action(true);
        let (tint, tag) = paint.tag();
        assert!(css.contains(&format!(
            "--accent-bg-color: {}; --accent-fg-color: {}",
            to_hex(fill),
            to_hex(ink)
        )));
        assert!(css.contains(&format!("button.suggested-action:enabled {{ background-image: none; background-color: {}; color: {}",to_hex(fill),to_hex(ink))));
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
            let ground = card(dark);
            check(
                &rules(blue),
                AccentPaint::new(painted_accent(blue, dark), dark, ground),
            );
            tessera_ui_test_support::conformance::assert_accent_paint(dark, ground, |paint| {
                check(&super::super::user_accent::rules(), paint);
            });
        }
    }

    #[test]
    fn accent_custom_theme_ground_reaches_the_tag_and_link() {
        let ground = [217, 227, 237];
        let accent = [53, 132, 228];
        check(
            &label_rules("window", accent, false, ground),
            AccentPaint::new(accent, false, ground),
        );
    }
}
