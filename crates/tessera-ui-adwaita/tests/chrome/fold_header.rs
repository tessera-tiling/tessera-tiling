// SPDX-License-Identifier: GPL-3.0-or-later
//! A fold's header reads as a row of its list, at both widths and in both appearances: the title
//! at the start in the weight the core gives a header's name, never the bold of a button, and the
//! divider the core declares above each fold that follows another in one list.

use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_layout, settle_until};
use tessera_ui::toolkit::layout::FoldHeader;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_linux_test_support::gtk::descendants;

use std::rc::Rc;

use gtk4::glib::translate::IntoGlib;
use gtk4::prelude::*;
use tessera_ui::SectionId;

/// The weight `label` is drawn in: its own weight attribute, else the weight its style gives it.
fn drawn_weight(label: &gtk4::Label) -> i32 {
    let own = label.attributes().and_then(|list| {
        list.attributes().into_iter().find_map(|attribute| {
            (attribute.type_() == gtk4::pango::AttrType::Weight)
                .then(|| {
                    attribute
                        .downcast_ref::<gtk4::pango::AttrInt>()
                        .map(|int| int.value())
                })
                .flatten()
        })
    });
    own.unwrap_or_else(|| {
        label
            .pango_context()
            .font_description()
            .map_or(gtk4::pango::Weight::Normal.into_glib(), |font| {
                font.weight().into_glib()
            })
    })
}

/// Every fold of the About page (the Help folds) and of the Spacing page (More options), at
/// `width` in the given appearance.
pub(crate) fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("fold-header-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    for section in [SectionId::About, SectionId::Spacing] {
        let page = open.page(section);
        section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
        settle_until("the page to be allocated", || page.width() > 0);
        force_scheme(&open.window, dark);
        settle_layout();
        let label = format!("{style} {width}px dark={dark} {}", section.id());
        let toggles: Vec<gtk4::Widget> = descendants(&page)
            .into_iter()
            .filter(|widget| widget.has_css_class("tessera-fold") && widget.is_mapped())
            .collect();
        assert!(!toggles.is_empty(), "{label}: the page shows its folds");
        for toggle in &toggles {
            let labels: Vec<gtk4::Label> = descendants(toggle)
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                .collect();
            let title = labels.first().expect("the fold's title");
            let name = title.text();
            // The text starts where the title starts: a centred title starts further in.
            assert!(
                title.layout_offsets().0 < 1,
                "{label}: the title `{name}` stands at the start of its header, not at {}",
                title.layout_offsets().0
            );
            assert_eq!(
                drawn_weight(title),
                i32::from(FoldHeader::STANDARD.name_weight.css()),
                "{label}: the title `{name}` takes the header's name weight"
            );
            for note in labels.iter().skip(1).filter(|note| note.is_mapped()) {
                assert_eq!(
                    drawn_weight(note),
                    gtk4::pango::Weight::Normal.into_glib(),
                    "{label}: the note `{}` of `{name}` reads in the regular weight",
                    note.text()
                );
            }
        }
        // A fold that follows a fold in one list carries the divider above it.
        let cards: Vec<gtk4::Widget> = toggles
            .iter()
            .filter_map(|toggle| toggle.parent())
            .collect();
        for card in &cards {
            let follows_a_fold = card
                .prev_sibling()
                .is_some_and(|previous| cards.contains(&previous));
            if follows_a_fold {
                #[allow(deprecated)]
                let top = card.style_context().border().top();
                assert!(
                    top > 0,
                    "{label}: a fold under another fold draws the divider above it"
                );
            }
        }
    }
    drop(open);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_fold_header_reads_as_a_row_of_its_list() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            for width in WIDTHS {
                for dark in [false, true] {
                    check(style, &look, width, dark);
                }
            }
        }
    });
}
