// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of every page in every shipped language, at one width of the window.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

use super::super::{cut_on_page, new_pages, open_folds, settle_page_layout, sidebar, sidebar_rows};
use super::{OpenPreferences, descendants};

/// Checks every page of a window of `look`, `width` wide, with its folds open: no text of the page
/// is shortened, the keys of a chord stand on one line, and the page name is whole wherever the
/// window shows it.
pub fn assert_whole_texts(look: &Rc<dyn GtkLook>, width: u32) {
    let mut faults = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        let words = Localizer::with_locale(locale);
        let open = new_pages(Rc::clone(look))
            .id(&format!("wholeTexts.{}.w{width}", locale.replace('-', "")))
            .locale(locale)
            .size(width as i32, 900)
            .open();
        let offered = SECTIONS.iter().map(|section| section.id);
        for section in offered.filter(|section| section.offered(&open.model)) {
            open_folds(&open.page(section));
            let name = section.title(&words);
            let cut = cut_on_page(&open, section)
                .into_iter()
                .chain(split_chords(&open.page(section)))
                .chain(cut_name(&open, &open.page(section), &name));
            faults.extend(cut.map(|cut| format!("{locale}, {}: {cut}", section.id())));
        }
        if width > tessera_ui_test_support::conformance::SWEPT_WIDTHS[0] {
            let rows = sidebar_rows(&sidebar(open.window.upcast_ref()));
            faults.extend(
                rows.iter()
                    .flat_map(|row| labels(row.upcast_ref()))
                    .filter(|label| label.layout().is_ellipsized())
                    .map(|label| format!("{locale}, sidebar: '{}' is shortened", label.text())),
            );
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The labels on screen under `root` that show a text.
fn labels(root: &gtk4::Widget) -> Vec<gtk4::Label> {
    descendants(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
        .filter(|label| label.is_mapped() && !label.text().is_empty())
        .collect()
}

/// The faults of the page name outside the page: in the header, the page selector and the title.
fn cut_name(open: &OpenPreferences, page: &gtk4::Widget, name: &str) -> Vec<String> {
    let shown: Vec<_> = labels(open.window.upcast_ref())
        .into_iter()
        .filter(|label| !label.is_ancestor(page) && label.text().contains(name))
        .collect();
    let titled = open
        .window
        .title()
        .is_some_and(|title| title.contains(name));
    if shown.is_empty() && !titled {
        return vec![format!("the window does not name '{name}'")];
    }
    shown
        .iter()
        .filter(|label| label.layout().is_ellipsized())
        .map(|label| format!("the name '{}' is shortened", label.text()))
        .collect()
}

/// The chords of `page` whose second key is on another line than the first one.
fn split_chords(page: &gtk4::Widget) -> Vec<String> {
    settle_page_layout();
    let mut faults = Vec::new();
    for group in descendants(page) {
        let caps: Vec<_> = children_of(&group)
            .into_iter()
            .filter(|cap| cap.is_mapped() && cap.has_css_class("keycap"))
            .collect();
        let [first, second, ..] = caps.as_slice() else {
            continue;
        };
        let middle = |cap: &gtk4::Widget| {
            let bounds = cap.compute_bounds(page).expect("a key is laid out");
            bounds.y() + bounds.height() / 2.0
        };
        if (middle(first) - middle(second)).abs() > first.height() as f32 / 2.0 {
            let keys: Vec<_> = caps.iter().flat_map(labels).map(|key| key.text()).collect();
            faults.push(format!("the chord {keys:?} breaks after its first key"));
        }
    }
    faults
}

/// The children of `group`, each without the slot a flow puts around it.
fn children_of(group: &gtk4::Widget) -> Vec<gtk4::Widget> {
    super::super::children(group)
        .filter_map(|child| {
            if child.is::<gtk4::FlowBoxChild>() {
                child.first_child()
            } else {
                Some(child)
            }
        })
        .collect()
}
