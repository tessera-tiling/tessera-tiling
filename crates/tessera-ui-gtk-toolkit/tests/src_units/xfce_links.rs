// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style.rs: mod xfce_link_tests {
use gtk4::prelude::*;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::{PreferencesModel, navigation::SectionId};

use crate::support::test_helpers::*;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::bare_page;
use tessera_ui_gtk_toolkit::preferences::style::rules::xfce_rules;
use tessera_ui_gtk_toolkit::preferences::style::*;

fn services_of(settings: tessera_settings::Settings) -> PreferencesServices {
    let model = PreferencesModel::from_config(settings, &Localizer::with_locale("en"));
    PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())))
}

type W = gtk4::Widget;

fn find(root: &W, hit: &dyn Fn(&W) -> bool, out: &mut Vec<W>) {
    if hit(root) {
        out.push(root.clone());
    }
    let mut child = root.first_child();
    while let Some(c) = child {
        find(&c, hit, out);
        child = c.next_sibling();
    }
}

#[test]
fn the_stylesheet_keeps_the_disabled_ink() {
    let css = xfce_button_rules();
    assert!(css.contains("button.tessera-plain-button:disabled { opacity: 1;"));
    let css = disabled_ink_rules();
    assert!(css.contains("row:disabled label"));
    assert!(css.contains("opacity: 1; color: alpha(@theme_fg_color, 0.9)"));
}

/// The declarations of the one rule of the XFCE sheet whose selector ends in `target`.
fn xfce_rule<'a>(css: &'a str, target: &str) -> &'a str {
    let head = format!("window.{WINDOW_CLASS}.{XFCE_CLASS} {target} {{");
    let at = css.find(&head).expect("the rule") + head.len();
    &css[at..at + css[at..].find('}').expect("closes")]
}

/// The general button rule of the look rounds at 3 px; a chip that stands alone is a pill, the
/// monitors of the map keep the control radius, and a stepper is one box with square buttons.
#[test]
fn the_xfce_chips_are_pills_and_the_stepper_buttons_are_square() {
    let css = xfce_rules();
    let radius = |target: &str, value: &str| {
        let rule = xfce_rule(&css, target);
        assert!(
            rule.contains(&format!("border-radius: {value};")),
            "{target}: {rule}"
        );
    };
    radius(
        "button.tessera-drawn-chip:not(.tessera-icon-button)",
        "99px",
    );
    radius(".tessera-mon-nodes button.tessera-drawn-chip", "3px");
    radius(".tessera-stepper", "3px");
    radius(".tessera-stepper > button.tessera-stepper-button", "0");
}

/// The primary button paints the gradient of the prototype in the selection colour of the theme, so
/// a theme switch repaints it. The pressed face stays with the theme.
#[test]
fn the_xfce_primary_button_paints_the_selection_colour_of_the_theme() {
    let css = xfce_rules();
    let gradient = |target: &str, top: &str, bottom: &str| {
        let rule = xfce_rule(&css, target);
        let paint = format!(
            "background-image: linear-gradient(to bottom, shade(@theme_selected_bg_color, {top}), shade(@theme_selected_bg_color, {bottom}));"
        );
        assert!(rule.contains(&paint), "{target}: {rule}");
    };
    // A disabled button keeps the faded fill of the theme, so it never looks like one to press.
    gradient(
        "button.suggested-action:not(:disabled):not(:active)",
        "1.07",
        "0.99",
    );
    gradient(
        "button.suggested-action:hover:not(:disabled):not(:active)",
        "1.13",
        "1.05",
    );
}

/// The key of the search is muted ink on a filled cap (`.sidebar kbd`).
#[test]
fn the_search_key_is_muted_ink_on_a_filled_cap() {
    let css = stylesheet(&custom_drawn());
    let shared = css
        .lines()
        .find(|line| line.starts_with(".tessera-kbd {"))
        .expect("the shared rule of the key");
    assert!(
        shared.contains("background-color: alpha(@window_fg_color, 0.06);"),
        "{shared}"
    );
    let css = xfce_rules();
    let light = xfce_rule(&css, ".tessera-kbd");
    assert!(
        light.contains("color: alpha(@window_fg_color, 0.8);"),
        "{light}"
    );
    let dark = format!(
        "window.{WINDOW_CLASS}.{XFCE_CLASS}.tessera-dark .tessera-kbd {{ color: alpha(@theme_fg_color, 0.6); }}"
    );
    assert!(css.contains(&dark), "{dark}");
}

/// On a window that leaves the accent to its provider the selected Layouts row paints the
/// selection fill, and the accent ring appears only on keyboard focus.
#[test]
fn the_system_accent_selected_row_fills_and_rings_only_on_focus() {
    let css = system_accent_rings();
    let at = css
        .find(".tessera-area-current:not(.tessera-cycle-row)")
        .expect("the row rule");
    let end = at + css[at..].find('}').expect("closes");
    assert!(css[at..end].contains("background-color:"), "fill");
    assert!(
        !css[at..end].contains("box-shadow"),
        "no ring without focus"
    );
    assert!(css.contains(".tessera-area-current:not(.tessera-cycle-row):focus-visible"));
}

#[test]
fn the_hover_raises_the_text_from_muted_to_ink() {
    use tessera_ui::toolkit::names::Color;
    use tessera_ui_tables::gtk::GnomeHig;
    use tessera_ui_tables::gtk::chrome::TINT;
    // Pure CSS assertion: no display needed, runs headless on any host.
    let css = stylesheet(&custom_drawn());
    let ink = GnomeHig.color(Color::Text);
    let muted = GnomeHig.color(Color::SecondaryText);
    let raised = format!("alpha({ink}, {TINT})");
    assert_ne!(
        raised, muted,
        "the hover step is its own fill, not the muted text"
    );
    let hover = format!(":hover {{ background-color: {raised}; color: {ink}; }}");
    assert!(
        css.contains(&hover),
        "a hovered row lightens to the prototype step with ink text"
    );
    assert!(
        !css.contains(&format!(
            ":hover {{ background-color: {raised}; color: {muted}; }}"
        )),
        "no hover rule leaves the text muted"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_disabled_footer_button_keeps_its_ink() {
    display_test("a_disabled_footer_button_keeps_its_ink", || {
        let _guard = default_guard(None);
        let win = TestWindow::new(&[WINDOW_CLASS, XFCE_CLASS]);
        // The last layout of a cycle cannot be removed, so its Remove button is disabled.
        let one_layout = tessera_settings::Settings {
            layouts: vec![tessera_core::layout::LayoutId::Grid],
            ..tessera_settings::Settings::default()
        };
        let (_page, layouts) = bare_page(&PlainLook, &services_of(one_layout), SectionId::Layouts);
        // A longer cycle beside it: its Remove button is the enabled one to compare with.
        let (_cycle_page, cycle) = bare_page(
            &PlainLook,
            &services_of(tessera_settings::Settings::default()),
            SectionId::Layouts,
        );
        let book = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        book.append(&layouts);
        book.append(&cycle);
        win.window.set_default_size(900, 1600);
        win.window.set_child(Some(&book));
        win.present_and_settle();

        let mut off = Vec::new();
        find(
            layouts.upcast_ref(),
            &|w| w.is::<gtk4::Button>() && w.has_css_class("flat") && !w.is_sensitive(),
            &mut off,
        );
        let mut on = Vec::new();
        find(
            cycle.upcast_ref(),
            &|w| w.is::<gtk4::Button>() && w.has_css_class("flat") && w.is_sensitive(),
            &mut on,
        );
        let (off, on) = (
            off.first().expect("a disabled footer button"),
            on.first().expect("an enabled one"),
        );
        let (off_ink, on_ink) = (off.color(), on.color());
        assert!(
            (off_ink.alpha() - 0.9).abs() < 0.02 && off.opacity() >= 1.0,
            "the disabled button keeps nine tenths of the text ink, at full opacity: {off_ink:?} opacity {}",
            off.opacity()
        );
        assert!(
            (off_ink.red() - on_ink.red()).abs() < 0.01
                && (off_ink.green() - on_ink.green()).abs() < 0.01
                && (off_ink.blue() - on_ink.blue()).abs() < 0.01,
            "the disabled ink is the text colour, not a faded grey: off {off_ink} on {on_ink}"
        );
    });
}
