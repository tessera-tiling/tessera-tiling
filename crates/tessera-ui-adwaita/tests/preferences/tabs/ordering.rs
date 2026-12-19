// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use gtk4::prelude::*;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_window_renders_tabs_and_navigation_in_order() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");

        for locale in shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let model = PreferencesModel::from_config(Settings::default(), &localizer);

            for (style, look) in looks() {
                let app = crate::support::application(format!(
                    "app.tesseratiling.test.tab_ordering.{locale}.{style}"
                ));

                let window = tessera_ui_gtk_toolkit::present_preferences(
                    &app,
                    look.as_ref(),
                    &model,
                    std::rc::Rc::new(|_| ()),
                );

                let root = window.upcast_ref::<gtk4::Widget>();
                let stack = find_stack(root).expect("preferences stack found");
                let pages = stack.pages();
                assert_eq!(
                    pages.n_items() as usize,
                    SECTIONS.len(),
                    "{style}: stack page count mismatch"
                );

                for (i, section) in SECTIONS.iter().enumerate() {
                    let page = pages
                        .item(i as u32)
                        .expect("stack page exists")
                        .downcast::<gtk4::StackPage>()
                        .expect("is stack page");
                    assert_eq!(
                        page.name().as_deref(),
                        Some(section.slug),
                        "{style}: stack page {i} slug mismatch"
                    );
                    assert_eq!(
                        page.title().as_deref(),
                        Some(section.id.title(&localizer).as_str()),
                        "{style}: stack page {i} title mismatch for {locale}"
                    );
                }

                let nav_list = sections_list(root).expect("navigation sidebar list found");
                let nav_rows = sidebar_rows(&nav_list);

                // The sidebar lists only the sections the model offers, in table order.
                let offered: Vec<_> = SectionId::all()
                    .iter()
                    .copied()
                    .filter(|section| section.offered(&model))
                    .collect();
                assert_eq!(
                    nav_rows.len(),
                    offered.len(),
                    "{style}: navigation rows count mismatch"
                );

                for (i, (&section, row)) in offered.iter().zip(nav_rows.iter()).enumerate() {
                    let expected_title = section.title(&localizer);
                    let mut row_labels = Vec::new();
                    texts_under(row.upcast_ref(), &mut row_labels);
                    assert!(
                        row_labels.iter().any(|t| t == &expected_title),
                        "{style}: row {i} for {:?} in {locale} must contain {expected_title}, found {row_labels:?}",
                        section
                    );
                }

                for win in app.windows() {
                    win.destroy();
                }
            }
        }
    });
}
