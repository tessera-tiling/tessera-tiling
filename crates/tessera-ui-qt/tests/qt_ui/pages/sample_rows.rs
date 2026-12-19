// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page over the reference sample data, as the QML draws it: every sample row the
//! shared model carries (the custom scripts and the monitors) shows its text somewhere on the
//! page. The Pro pages are contributed by the Pro extension and tested there.

use crate::support;
use crate::support::fixtures::OpenWindow;
use tessera_ui::SectionId;

/// The texts of the visible items of the window; a form label's trailing colon is the
/// toolkit's, not part of the text.
fn visible_texts(open: &OpenWindow) -> Vec<String> {
    open.root
        .tree_dump()
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            line.split('\t')
                .nth(7)
                .map(|text| text.trim_end_matches(':').to_owned())
        })
        .collect()
}

crate::support::qt_tests! {
    fn every_sample_row_of_the_layouts_page_shows_its_text() {
        let open = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                tessera_ui::preferences::preview_monitors(model);
                tessera_ui::preferences::capture::reference(model);
            })
            .open();
        for (section, wanted) in [
            (SectionId::Layouts, &["foco-central.js", "grade-assimetrica.js", "Primary (DP-2)", "Vertical (DP-0)"][..]),
        ] {
            open.show(section);
            let missing = || {
                let texts = visible_texts(&open);
                wanted
                    .iter()
                    .filter(|text| !texts.iter().any(|shown| shown == *text))
                    .copied()
                    .collect::<Vec<_>>()
            };
            support::until(|| missing().is_empty());
            assert!(missing().is_empty(), "{section:?} draws no {:?}", missing());
        }
    }
}
