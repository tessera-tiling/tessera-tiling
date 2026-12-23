// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui_tables::adwaita::Libadwaita;

use super::*;

/// The rule-row vertical step comes from the look's shared measure, including its divider.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_rule_rows_keep_the_look_declared_step() {
    crate::support::synced(|| {
        let expected_step = Libadwaita.rule_row_step() as f32;
        for (style, look) in looks() {
            if style != "adwaita" {
                continue;
            }
            let areas = vec![
                assignment("firefox", &[], 0),
                assignment("slack", &[], 1),
                assignment("mail", &[], 2),
                assignment("notes", &[], 3),
            ];
            let (_open, page) = open_rules(style, look, vec![], areas, None);
            let list = support::find_named(&page, "rules.area-order").expect("the rule list");
            settle();
            let rows = std::cell::RefCell::new(Vec::new());
            support::find_widget(&list, &|widget| {
                if widget.has_css_class("tessera-rule-row") {
                    rows.borrow_mut()
                        .push(widget.compute_bounds(&page).expect("row bounds").y());
                }
                false
            });
            let rows = rows.into_inner();
            assert!(rows.len() >= 4, "{style}: {rows:?}");
            // The first row also says why it does not move up, so it can be taller.
            for pair in rows[1..].windows(2) {
                let step = pair[1] - pair[0];
                assert!(
                    (expected_step - 1.0..=expected_step + 1.0).contains(&step),
                    "{style}: step {step} in {rows:?}; expected {expected_step}",
                );
            }
        }
    });
}
