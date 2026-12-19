// SPDX-License-Identifier: GPL-3.0-or-later
//! At the smallest width (`WindowSpec::narrow_width`), the libadwaita preferences window shows
//! row titles, switch rows and dropdown values whole: no visible label
//! is ellipsized (a header label may give way when its tooltip carries the whole text), in every shipped catalog. The header title
//! has its own contract in `header_title_narrow`.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test
//! preferences_narrow_no_truncation -- --test-threads=1`.

use crate::support;
use crate::support::DISPLAY_PROFILES;
use crate::support::test_env;

const WIDTH: i32 = WindowSpec::PREFERENCES.narrow_width() as i32;

/// The width the window offers its content: the window less its shadow on both sides, as the
/// surface reports it.
fn inside_frame(window: &gtk4::ApplicationWindow) -> i32 {
    WIDTH - 2 * window.surface_transform().0 as i32
}

use crate::support::{
    NEW_PAGES, OpenPreferences, adwaita_look, collect_labels, cut_on_page, each_look, find_widget,
    new_pages, wait_until,
};

use gtk4::prelude::*;
use tessera_ui::toolkit::layout::WindowSpec;

/// The controls of the Mouse section the core gives a picture: one drawing each.
fn pictured_mouse_rows() -> usize {
    use std::collections::BTreeSet;
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preferences::navigation::{SECTIONS, SectionAnchors};

    SECTIONS
        .iter()
        .filter(|section| section.slug == tessera_ui::SectionId::Mouse.id())
        .filter_map(|section| match section.anchors {
            SectionAnchors::Controls(controls) => Some(controls),
            SectionAnchors::Shortcuts { .. } => None,
        })
        .flatten()
        .map(|control| control.anchor)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|anchor| RowDiagram::for_control(anchor).is_some())
        .count()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn titles_switches_and_dropdowns_are_not_truncated_at_400_px() {
    if !test_env::require_profile(
        "titles_switches_and_dropdowns_are_not_truncated_at_400_px",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("titles_switches_and_dropdowns_are_not_truncated_at_400_px") {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut faults = Vec::new();
        for locale in tessera_i18n::shipped_locales() {
            let open = OpenPreferences::builder(adwaita_look())
                .id(&format!("AdwNoTruncation.{}", locale.replace('-', "")))
                .locale(locale)
                .model(|model| model.active_tab = tessera_ui::SectionId::Application)
                .size(WIDTH, 900)
                .open();
            let window = open.window.clone();
            support::settle_for(60, std::time::Duration::from_millis(10));
            let root = window.clone().upcast::<gtk4::Widget>();
            let title = find_widget(&root, &|widget| widget.widget_name() == "section-title");
            // Adwaita logs "AdwToolbarView exceeds ... width" when the content asks for more
            // than the window offers (the window less its frame): no child may force it.
            let toolbar = find_widget(&root, &|w| w.widget_name() == "content-view")
                .expect("the window has its toolbar view");
            let (minimum, _, _, _) = toolbar.measure(gtk4::Orientation::Horizontal, -1);
            if minimum > inside_frame(&window) {
                faults.push(format!(
                    "{locale}: the toolbar view needs {minimum} px, {} are available",
                    inside_frame(&window)
                ));
            }
            let mut labels = Vec::new();
            collect_labels(&root, &mut labels);
            let shown = labels
                .iter()
                .filter(|label| label.is_mapped() && !label.text().is_empty())
                .filter(|label| label.tooltip_text().as_deref() != Some(label.text().as_str()))
                .filter(|label| {
                    title.as_ref().is_none_or(|title| {
                        label.upcast_ref::<gtk4::Widget>() != title && !label.is_ancestor(title)
                    })
                })
                .collect::<Vec<_>>();
            assert!(shown.len() > 3, "{locale}: the window shows its rows");
            let has = |name: &str| {
                find_widget(&root, &|widget| {
                    widget.type_().name() == name && widget.is_mapped()
                })
                .is_some()
            };
            assert!(
                has("AdwSwitchRow") || has("GtkSwitch"),
                "{locale}: a switch is shown"
            );
            assert!(
                has("AdwComboRow") || has("GtkDropDown"),
                "{locale}: a dropdown is shown"
            );
            for label in shown {
                if label.layout().is_ellipsized() {
                    let mut chain = Vec::new();
                    let mut up = Some(label.clone().upcast::<gtk4::Widget>());
                    while let Some(w) = up {
                        chain.push(format!(
                            "{}[{}]x{}",
                            w.type_().name(),
                            w.css_classes().join("."),
                            w.width()
                        ));
                        up = w.parent();
                        if chain.len() > 7 {
                            break;
                        }
                    }
                    faults.push(format!(
                        "{locale}: '{}' is ellipsized at {WIDTH} px {}",
                        label.text(),
                        chain.join(" < ")
                    ));
                }
            }
            window.destroy();
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_new_pages_fit_at_the_minimum_width_in_the_longest_locale() {
    let test = "the_new_pages_fit_at_the_minimum_width_in_the_longest_locale";
    if !test_env::require_profile(test, DISPLAY_PROFILES) {
        return;
    }
    each_look(|style, look| {
        let mut faults = Vec::new();
        // German and Russian carry the longest words of the shipped catalogs.
        for locale in ["de", "ru"] {
            let open = new_pages(look.clone())
                .id(&format!(
                    "NarrowNewPages.{style}.{}",
                    locale.replace('-', "")
                ))
                .locale(locale)
                .size(WIDTH, 900)
                .open();
            assert!(wait_until(
                || open.window.is_mapped() && open.window.width() > 0
            ));
            let root = open.window.clone().upcast::<gtk4::Widget>();
            for section in NEW_PAGES {
                faults.extend(
                    cut_on_page(&open, section)
                        .into_iter()
                        .map(|cut| format!("{locale} {cut}")),
                );
                if style == "adwaita" {
                    // As above: the toolbar view must fit the window less its frame.
                    let toolbar = find_widget(&root, &|w| w.widget_name() == "content-view")
                        .expect("the window has its toolbar view");
                    let (minimum, _, _, _) = toolbar.measure(gtk4::Orientation::Horizontal, -1);
                    if minimum > inside_frame(&open.window) {
                        faults.push(format!(
                            "{locale} {}: the toolbar view needs {minimum} px, {} are available",
                            section.id(),
                            inside_frame(&open.window)
                        ));
                    }
                } else {
                    // Plain look: the chrome's floor lifted, nothing on the page widens the window.
                    open.window.set_size_request(-1, -1);
                    let (minimum, _, _, _) = open.window.measure(gtk4::Orientation::Horizontal, -1);
                    if minimum > WIDTH {
                        faults.push(format!(
                            "{locale} {}: needs {minimum} px (shadow included), above {WIDTH} px",
                            section.id()
                        ));
                    }
                }
            }
            open.window.destroy();
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}

/// At 400 px the diagrams leave the narrow form: the four mouse rows keep their
/// pictures out of the narrow form, so the titles and the help take the width up to the
/// switch.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_mouse_drawings_are_hidden_at_400_px() {
    let test = "the_mouse_drawings_are_hidden_at_400_px";
    if !test_env::require_profile(test, DISPLAY_PROFILES) || !support::libadwaita_or_unrun(test) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(adwaita_look())
            .id("AdwMouseDrawings")
            .locale("en")
            .model(|model| model.active_tab = tessera_ui::SectionId::Mouse)
            .size(WIDTH, 900)
            .open();
        let window = open.window.clone();
        support::settle_for(60, std::time::Duration::from_millis(10));

        // The about page paints a brand mark of its own: the four are the mouse rows'.
        let drawings = support::widgets_under(&open.page(tessera_ui::SectionId::Mouse))
            .into_iter()
            .filter(|widget| widget.has_css_class("row-diagram"))
            .collect::<Vec<_>>();
        assert_eq!(
            drawings.len(),
            pictured_mouse_rows(),
            "the page builds one drawing for each row the core pictures"
        );
        for drawing in &drawings {
            assert!(
                !drawing.is_mapped(),
                "a drawing is shown at {WIDTH} px: {}",
                drawing.width()
            );
        }
        window.destroy();
    });
}
