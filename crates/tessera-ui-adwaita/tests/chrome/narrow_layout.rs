// SPDX-License-Identifier: GPL-3.0-or-later
//! At 430 px (a narrow width) the compact form keeps each native control readable:
//! the About copy button is not squeezed into a column, the Rules key caps sit on one row, and the
//! area cards and layout rows wrap their text instead of ending it in an ellipsis.
//!
//! Run under the virtual display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test preferences_narrow_layout`.

use crate::support;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;

use crate::support::{find_widget, looks, new_pages, settle_until, walk};

const NARROW: i32 = 430;
const LOCALE: &str = "pt-BR";

fn open(
    look: std::rc::Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>,
    section: SectionId,
) -> (support::OpenPreferences, gtk4::Widget) {
    let open = new_pages(look)
        .id(&format!("narrow-layout-{}", section.id()))
        .locale(LOCALE)
        // Area names long enough to need the second line.
        .model(|model| {
            for row in &mut model.workspace_layout_rows {
                row.name = format!("Área de trabalho {}", row.workspace + 1);
            }
        })
        .size(NARROW, 900)
        .open();
    let page = open.page(section);
    support::section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
    settle_until("the page to be allocated", || page.width() > 0);
    (open, page)
}

fn bounds(widget: &gtk4::Widget, root: &gtk4::Widget) -> gtk4::graphene::Rect {
    widget.compute_bounds(root).expect("widget has bounds")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_about_copy_button_is_not_squeezed_beside_the_card_text() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let text = Localizer::with_locale(LOCALE).text("ui-button-about-copy");
        for (style, look) in looks() {
            let (open, page) = open(look, SectionId::About);
            let copy = find_widget(&page, &|w| {
                // The button is named by its own caption, which the core's tree gives it.
                w.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                    support::button_label(button).as_deref() == Some(text.as_str())
                })
            })
            .expect("the copy button");
            // One syllable per line was a ~40 px column; two lines of words need ~100 px.
            assert!(
                copy.width() >= 100,
                "{style}: the copy button is {} px wide",
                copy.width()
            );
            drop(open);
        }
    });
}

/// The key caps of the order hint, in the order the hint shows them: literal, so a wrong cap in
/// the core fails here instead of being echoed back (`Alt` is the same in every shipped locale).
fn hint_keys() -> Vec<String> {
    ["Alt", "↑", "↓"].map(String::from).to_vec()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rules_order_hint_keeps_its_keys_in_order_and_whole() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (open, page) = open(look, SectionId::Rules);
            // The caps sit in one box beside the sentence (a flow child of their own when the
            // group wraps), each a label with the `keycap` class.
            let first_cap = find_widget(&page, &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|l| l.has_css_class("keycap"))
            })
            .unwrap_or_else(|| panic!("{style}: the order hint with its key caps"));
            let keys = first_cap.parent().expect("the keys box");
            let mut caps = Vec::new();
            let mut child = keys.first_child();
            while let Some(widget) = child {
                if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                    assert!(
                        !label.layout().is_ellipsized(),
                        "{style}: the part {:?} keeps whole",
                        label.text()
                    );
                    if label.has_css_class("keycap") {
                        caps.push(label.text().to_string());
                    }
                }
                child = widget.next_sibling();
            }
            assert_eq!(
                caps,
                hint_keys(),
                "{style}: the caps keep their order and stay whole"
            );
            let slot = match keys.parent() {
                Some(parent) if parent.is::<gtk4::FlowBoxChild>() => parent,
                _ => keys.clone(),
            };
            let sentence = slot
                .prev_sibling()
                .map(|prev| {
                    prev.clone()
                        .downcast::<gtk4::FlowBoxChild>()
                        .ok()
                        .and_then(|flow| flow.child())
                        .unwrap_or(prev)
                })
                .and_then(|widget| widget.downcast::<gtk4::Label>().ok())
                .unwrap_or_else(|| panic!("{style}: the sentence of the order hint"));
            assert!(
                !sentence.layout().is_ellipsized(),
                "{style}: the hint wraps instead of ending in an ellipsis"
            );
            let width = bounds(&slot, &page).width();
            assert!(
                width <= page.width() as f32,
                "{style}: the keys are {width} px wide in a {} px page",
                page.width()
            );
            drop(open);
        }
    });
}

/// Every shown label under a widget with `class`, with whether it ends in an ellipsis.
fn labels_under(page: &gtk4::Widget, class: &str) -> Vec<(String, bool)> {
    let mut found = Vec::new();
    walk(page, &mut |w| {
        if w.has_css_class(class) {
            walk(w, &mut |inner| {
                if let Some(label) = inner.downcast_ref::<gtk4::Label>()
                    && inner.is_mapped()
                {
                    found.push((label.text().to_string(), label.layout().is_ellipsized()));
                }
            });
        }
    });
    found
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn area_cards_keep_their_name_on_one_line_and_cut_nothing_else() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (open, page) = open(look, SectionId::Session);
            let labels = labels_under(&page, "tessera-drawn-card");
            assert!(!labels.is_empty(), "{style}: no area card label is shown");
            // The names of a row stand on one line, so a long one moves no card.
            let mut names = Vec::new();
            walk(&page, &mut |w| {
                if let Some(label) = w.downcast_ref::<gtk4::Label>()
                    && w.is_mapped()
                    && label.text().starts_with("Área de trabalho")
                    && w.ancestor(gtk4::FlowBox::static_type()).is_some()
                {
                    names.push((label.text().to_string(), label.layout().line_count()));
                }
            });
            assert!(
                !names.is_empty() && names.iter().all(|(_, lines)| *lines == 1),
                "{style}: area names {names:?}"
            );
            assert!(
                labels
                    .iter()
                    .all(|(text, cut)| !cut || text.starts_with("Área de trabalho")),
                "{style}: area cards cut {labels:?}"
            );
            drop(open);
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_layout_gallery_cards_wrap_their_text_instead_of_ending_in_an_ellipsis() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (open, page) = open(look, SectionId::Layouts);
            let labels = labels_under(&page, "tessera-drawn-card");
            assert!(
                !labels.is_empty(),
                "{style}: no gallery card label is shown"
            );
            assert!(
                labels.iter().all(|(_, cut)| !cut),
                "{style}: gallery cards cut {labels:?}"
            );
            drop(open);
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cycle_list_keeps_its_rows_whole_at_430_px() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let (open, page) = open(look, SectionId::Layouts);
            let row = find_widget(&page, &|w| w.has_css_class("tessera-cycle-row"))
                .unwrap_or_else(|| panic!("{style}: a cycle row"));
            let scroller = std::iter::successors(row.parent(), |w| w.parent())
                .find(|w| w.is::<gtk4::ScrolledWindow>())
                .unwrap_or_else(|| panic!("{style}: the list scrolls"));
            assert!(
                scroller.height() >= 3 * row.height(),
                "{style}: the cycle list is {} px for rows of {} px",
                scroller.height(),
                row.height()
            );
            drop(open);
        }
    });
}
