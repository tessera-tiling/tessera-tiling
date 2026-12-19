// SPDX-License-Identifier: GPL-3.0-or-later
//! The sections and controls inventoried, sub-controls named by pages, and the
//! check that the table and neutral index list the same controls.

use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::LazyLock;

use tessera_i18n::Localizer;
use tessera_ui::build_search_index;
use tessera_ui::preferences::navigation::{SectionId, anchor_of_key};
use tessera_ui_gtk_toolkit::profile::GtkProfile;
use tessera_ui_test_support::conformance::{page_conditions, state_built_anchors};

use super::controls::CONTROLS;
use super::session::model_with_looks;

pub const TABLED: [SectionId; 6] = [
    SectionId::Application,
    SectionId::Session,
    SectionId::Layouts,
    SectionId::Rules,
    SectionId::Mouse,
    SectionId::About,
];

/// Anchors a section page draws besides [`CONTROLS`]: the sub-controls one control groups in
/// its row (pickers, sliders, add/remove buttons) and the named containers the tests frame by,
/// plus the rows a page builds but leaves out for the state it is in. Derived from the same
/// trees the conformance [`state_built_anchors`] reads, so it cannot drift from the pages; `en`
/// is the locale the index and the widgets share (keys and labels differ across locales, anchors
/// do not).
///
/// The first term is every anchor the default model builds that is not a searchable control --
/// the sub-controls and containers, which `is_shown` may report hidden. The second is the
/// [`page_conditions`] rows, drawn only under a state (a host that offers the choice): a page
/// builds those but hides them until the state holds, so a hidden one is expected, not a defect.
pub static SUBCONTROLS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = model_with_looks(&localizer);
    state_built_anchors::<GtkProfile>(&model, &localizer)
        .into_iter()
        .filter(|anchor| {
            !CONTROLS
                .iter()
                .any(|control| control.anchor == anchor.as_str())
        })
        .chain(
            page_conditions()
                .iter()
                .copied()
                .map(|(anchor, _)| anchor.to_owned()),
        )
        .collect()
});

/// The index and hand-written inventory list the same controls, per section:
/// same keys, anchors and labels, in the same order. Labels come from the
/// core catalogue, not duplicate text. `search_index_covers_every_section_in_every_locale`
/// holds the other locales to the same keys.
#[test]
fn hand_written_table_matches_the_index_in_en_and_pt_br() {
    for control in CONTROLS {
        let prefix = match control.section {
            // Diagnostics sits on the About page (9acbfbb6) and keeps its `debug.` keys.
            SectionId::About if control.key.starts_with("debug.") => "debug",
            // The main pane controls keep their `session.` keys on the Layouts page.
            SectionId::Layouts if control.key.starts_with("session.") => "session",
            other => other.id(),
        };
        assert!(
            TABLED.contains(&control.section)
                && (control.key.starts_with(prefix)
                    || control.key.starts_with(control.section.id())),
            "{} sits in the wrong section",
            control.key
        );
    }
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let index = build_search_index(&localizer);
        for section in TABLED {
            let actual: Vec<_> = index
                .entries_for(section)
                .iter()
                .map(|e| (e.key.clone(), e.anchor.clone(), e.label.clone()))
                .collect();
            let expected: Vec<_> = CONTROLS
                .iter()
                .filter(|c| c.section == section)
                .map(|c| {
                    let label_id = anchor_of_key(c.key)
                        .unwrap_or_else(|| panic!("{} has no core anchor", c.key))
                        .label_id;
                    (
                        c.key.to_owned(),
                        c.anchor.to_owned(),
                        localizer.text(label_id),
                    )
                })
                .collect();
            let only_in_index: Vec<_> = actual.iter().filter(|r| !expected.contains(r)).collect();
            let only_in_table: Vec<_> = expected.iter().filter(|r| !actual.contains(r)).collect();
            assert!(
                only_in_index.is_empty() && only_in_table.is_empty(),
                "{locale}/{}: only in the index {only_in_index:?}; only in the table {only_in_table:?}",
                section.id()
            );
            assert_eq!(
                actual,
                expected,
                "{locale}/{}: order and catalogue labels",
                section.id()
            );
        }
    }
}
