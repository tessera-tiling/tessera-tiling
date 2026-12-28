// SPDX-License-Identifier: GPL-3.0-or-later
//! The user accent on the GTK display: while the core holds one ([`tessera_ui::accent`]), the
//! accent variables and the rules that ring, tint and fill with the accent take it, for both
//! schemes, over the system accent the stylesheet paints by default. With none in force the
//! provider holds no rules, so the system accent stays the default and the fallback.

use std::cell::RefCell;

use tessera_ui::EnvironmentAppearance;
use tessera_ui::accent::{to_hex, user_accent};
use tessera_ui_tables::gtk::DARK_CLASS;
use tessera_ui_tables::gtk::chrome::{OUTLINE_WIDTH, RING_OUTLINE};

use super::WINDOW_CLASS;
use super::legible_accent::{label_rules, preference_paint, user_preference_rules};

thread_local! {
    /// The provider holding the rules, and whether this thread listens for accent changes.
    static STATE: RefCell<Option<gtk4::CssProvider>> = const { RefCell::new(None) };
}

/// The rules of one scheme: `scope` is empty for light, the dark class for dark.
fn scheme_rules(scope: &str, raw: [u8; 3], dark: bool) -> String {
    let paint = preference_paint(raw, dark);
    let accent = paint.control_mark();
    let a = to_hex(accent);
    let focus = to_hex(tessera_ui::toolkit::focus_ring::color(dark));
    let width = tessera_ui::toolkit::focus_ring::WIDTH;
    let offset = tessera_ui::toolkit::focus_ring::Ringed::ListRow.outset() - width;
    let on = to_hex(paint.symbol());
    let w = format!("window.{WINDOW_CLASS}{scope}");
    let labels = label_rules(&w, accent, paint) + &user_preference_rules(&w, paint, dark);
    format!(
        "\
{labels}
{w} *:focus-visible:focus {{ outline: {width}px solid {focus}; }}
{w}:not(.{system}) .tessera-area-card.tessera-area-current {{ border-color: {a}; }}
{w} .tessera-sidebar .navigation-sidebar row:focus-visible, \
{w} .tessera-sidebar .navigation-results button:focus-visible \
{{ outline: {OUTLINE_WIDTH} solid {focus}; outline-offset: -{OUTLINE_WIDTH}; }}
{w} row.tessera-cycle-row:focus-visible, {w} button.tessera-add-row:focus-visible {{ outline: {width}px solid {focus}; outline-offset: {offset}px; }}
{w} .tessera-area-current:not(.tessera-cycle-row) {{ box-shadow: {RING_OUTLINE} {a}; }}
{w} switch:checked {{ background-color: {a}; background-image: none; border-color: {a}; }}
{w} switch:checked > slider {{ background-color: {on}; background-image: none; }}
{w} scale > trough > highlight, {w} scale > trough > slider {{ background-color: {a}; background-image: none; border-color: {a}; }}
",
        system = super::SYSTEM_ACCENT_CLASS,
    )
}

/// The stylesheet of the user accent in force; empty while the system accent is.
pub(crate) fn rules() -> String {
    if super::GtkEnvironmentAppearance.prefers_high_contrast() {
        return String::new();
    }
    let Some(raw) = user_accent() else {
        return String::new();
    };
    // The dark scope comes last, so its extra class wins where both apply.
    scheme_rules("", raw, false) + &scheme_rules(&format!(".{DARK_CLASS}"), raw, true)
}

/// Loads the rules of the accent in force into the display's provider, made on first use.
pub(super) fn sync() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let provider = state.get_or_insert_with(|| {
            let provider = gtk4::CssProvider::new();
            // Above the stylesheet of the window (`scheme::install`, APPLICATION + 1), whose
            // rules of the same specificity paint the system accent.
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 3,
            );
            provider
        });
        provider.load_from_string(&rules());
    });
}

/// Puts the user accent on the display and keeps it in step with the core: once per thread.
pub fn install() {
    thread_local! {
        static LISTENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if !LISTENING.with(|listening| listening.replace(true)) {
        tessera_ui::plugin::connect_accent_changed(|_| sync());
    }
    sync();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_user_accent_there_are_no_rules_and_with_one_both_schemes_paint_it() {
        tessera_ui::plugin::notify_accent(None);
        assert!(rules().is_empty(), "the system accent stays the default");

        tessera_ui::plugin::notify_accent(Some([0x33, 0x66, 0x99]));
        let css = rules();
        assert_eq!(
            css.matches("--accent-bg-color: #336699").count(),
            2,
            "both schemes keep the raw pick for the face"
        );
        assert!(
            css.contains("switch:checked { background-color: #336699; background-image: none;"),
            "the checked switch track is a solid light accent, covering a theme image"
        );
        assert!(
            css.contains(&format!(".{DARK_CLASS} {{ --accent-color")),
            "dark scope"
        );
        assert!(css.find("--accent-bg-color").unwrap() < css.rfind(DARK_CLASS).unwrap());
        tessera_ui::plugin::notify_accent(None);
    }
}
