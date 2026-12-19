// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules and Shortcuts pages of the XFCE look: a pattern stays on its line, a rule row
//! draws stroked chevrons and the regex mark, a button is one control of the look's table high.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use support::{descendants, new_pages, section_stack, settle, settle_layout};

fn open_page(id: &str, section: SectionId) -> (support::OpenPreferences, gtk4::Widget) {
    gtk4::init().expect("GTK display is available");
    let open = new_pages(Rc::new(PlainLook::xfce())).id(id).open();
    for _ in 0..4 {
        settle();
    }
    section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
    for _ in 0..4 {
        settle();
    }
    settle_layout();
    let page = open.page(section);
    (open, page)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_rules_pattern_stays_on_one_line_and_rows_draw_marks() {
    gtk4::test_synced(|| {
        let (_open, page) = open_page("rulesParity.xfce", SectionId::Rules);
        let all = descendants(&page);
        assert!(
            all.iter()
                .filter_map(|w| w.downcast_ref::<gtk4::Label>())
                .any(|l| {
                    !l.wraps() && l.ellipsize() == gtk4::pango::EllipsizeMode::End && l.is_mapped()
                }),
            "a pattern the core caps at one line neither wraps nor grows a second line"
        );
        let marks = all
            .iter()
            .filter(|w| w.is::<gtk4::DrawingArea>() && w.width() == 16 && w.height() == 16)
            .count();
        assert!(
            marks > 0,
            "the chevrons and the regex mark are drawn strokes"
        );
        assert!(
            all.iter().all(
                |w| w.downcast_ref::<gtk4::Image>().is_none_or(|i| !matches!(
                    i.icon_name().as_deref(),
                    Some("pan-up-symbolic" | "pan-down-symbolic")
                ))
            ),
            "no filled triangle stands for a chevron"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_shortcuts_buttons_are_one_control_high() {
    gtk4::test_synced(|| {
        let (_open, page) = open_page("buttonParity.xfce", SectionId::Shortcuts);
        let captions: Vec<_> = tessera_i18n::shipped_locales()
            .iter()
            .flat_map(|locale| {
                let localizer = Localizer::with_locale(locale);
                ["ui-shortcut-change", "ui-shortcuts-more"].map(|id| localizer.text(id))
            })
            .collect();

        let buttons: Vec<_> = descendants(&page)
            .into_iter()
            .filter(|w| {
                w.downcast_ref::<gtk4::Label>().is_some_and(|l| {
                    let text = l.text();
                    captions
                        .iter()
                        .any(|caption| caption.as_str() == text.as_str())
                })
            })
            .filter_map(|l| l.ancestor(gtk4::Button::static_type()))
            .filter(|b| b.is_mapped())
            .collect();
        assert!(!buttons.is_empty(), "the page shows the change buttons");
        let control = {
            use tessera_ui::toolkit::layout::TranslationTable;
            use tessera_ui::toolkit::names::ControlSize;
            tessera_ui_tables::gtk::XfceGreybird.control_size(ControlSize::Regular)
        };
        for b in buttons {
            assert!(
                u32::try_from(b.height()).expect("a height") <= control + 2,
                "a button is one control ({control} px) high, not {}",
                b.height()
            );
        }
    });
}

/// A framed group's row that holds a flush card adds no padding of its own: the card pads its
/// rows, so the page does not grow a second inset around it (prototype: card content at the
/// card's own padding).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_flush_card_rows_add_no_padding() {
    gtk4::test_synced(|| {
        let (_open, page) = open_page("flushRow.xfce", SectionId::Application);
        let rows: Vec<_> = descendants(&page)
            .into_iter()
            .filter(|w| w.has_css_class("tessera-flush-row") && w.is_mapped())
            .collect();
        assert!(
            !rows.is_empty(),
            "the page holds flush cards in framed rows"
        );
        for row in rows {
            let child = row
                .downcast_ref::<gtk4::ListBoxRow>()
                .and_then(|r| r.child())
                .expect("a row holds its card");
            assert_eq!(
                (child.width(), child.height()),
                (row.width(), row.height()),
                "the card fills its row with no inset"
            );
        }
    });
}

/// The prototype draws a row description at 0.9 em of the title in the muted colour, and the
/// narrow page keeps a 14 px side margin: measured on the Xfce look at 430 px.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_rule_descriptions_are_smaller_than_titles_and_the_narrow_margin_is_14_px() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = new_pages(Rc::new(PlainLook::xfce()))
            .id("rulesDescription.xfce")
            .size(430, 900)
            .open();
        section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Rules.id());
        for _ in 0..4 {
            settle();
        }
        settle_layout();
        let page = open.page(SectionId::Rules);
        let size = |label: &gtk4::Label| label.pango_context().font_description().map(|f| f.size());
        let labels: Vec<_> = descendants(&page)
            .into_iter()
            .filter_map(|w| w.downcast::<gtk4::Label>().ok())
            .filter(|l| l.is_mapped())
            .collect();
        let description = labels
            .iter()
            .find(|l| {
                l.has_css_class(tessera_ui_tables::gtk::SECONDARY_CLASS)
                    || l.has_css_class("dim-label")
            })
            .expect("the page has a description");
        let title = labels
            .iter()
            .find(|l| {
                !l.has_css_class(tessera_ui_tables::gtk::SECONDARY_CLASS)
                    && !l.has_css_class("dim-label")
            })
            .expect("the page has a title");
        assert!(
            size(description) < size(title),
            "the description is smaller than the title: {:?} vs {:?}",
            size(description),
            size(title)
        );
        let root = open.window.upcast_ref::<gtk4::Widget>();
        let left = page.compute_bounds(root).expect("bounds").x();
        assert!(
            (left - 14.0).abs() <= 0.5,
            "the narrow page starts {left} px from the window edge, the prototype keeps 14 px"
        );
    });
}
