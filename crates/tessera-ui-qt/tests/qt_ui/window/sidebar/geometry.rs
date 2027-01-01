// SPDX-License-Identifier: GPL-3.0-or-later
//! Sidebar separator and caption-rule geometry follow the neutral values.

use super::*;

crate::support::qt_tests! {
    /// The line over About has the thickness, the distances and the insets the core declares.
    /// The distance above is measured from the row's own box: the style keeps a margin under
    /// the painted row.
    fn the_sidebar_line_stands_above_about_in_the_core_geometry() {
        let open = open();
        let drawn = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Kde);
        let line = drawn.sidebar_separator;
        let about = open
            .state
            .pages()
            .iter()
            .position(|page| page.section == SectionId::About)
            .expect("the sidebar offers About");
        let rect = |name: &str| {
            open.root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the sidebar draws no {name}"))
        };
        let above = rect(&format!("section-{}", about - 1));
        let item = rect(&format!("section-{about}"));
        let row = rect(&format!("section-{about}-row"));
        let [x, y, width, height] = rect("group-separator");
        for (what, found, wanted) in [
            ("thickness", height, line.thickness),
            ("distance to the row above", y - (above[1] + above[3]), line.gap_above),
            ("distance to the row below", row[1] - (y + height), line.gap_below),
            ("inset at the start", x - item[0], line.inset),
            ("inset at the end", item[0] + item[2] - (x + width), line.inset),
        ] {
            assert!(
                (found - f64::from(wanted)).abs() <= 0.5,
                "{what}: {found}, the core declares {wanted}; line at {:?}, row at {row:?}",
                [x, y, width, height]
            );
        }
        keep_both_schemes(open.root, "sidebar-line");
    }

    /// The rule over a caption stands between the row above and the words, at the distances the
    /// core declares.
    fn the_caption_rule_stands_over_the_caption_in_the_core_geometry() {
        use tessera_ui::toolkit::design_values::DesignValues;
        let open = open();
        let pages = open.state.pages();
        let first = (1..pages.len())
            .find(|&at| !pages[at].group.is_empty() && pages[at].group != pages[at - 1].group)
            .expect("the sidebar has a second titled group");
        let rect = |name: &str| {
            open.root
                .item_rect(name)
                .unwrap_or_else(|| panic!("the sidebar draws no {name}"))
        };
        let above = rect(&format!("section-{}", first - 1));
        let rule = rect(&format!("group-rule-{first}"));
        let header = format!("group-header-{}", pages[first].group);
        for (what, found, wanted) in [
            ("over the rule", rule[1] - (above[1] + above[3]), DesignValues::QT_CAPTION_RULE_ABOVE),
            ("from the rule to the caption", rect(&header)[1] - (rule[1] + rule[3]), 0),
            ("over the words", open.number(&header, "topPadding"), DesignValues::QT_CAPTION_PAD_TOP),
            ("under the words", open.number(&header, "bottomPadding"), DesignValues::QT_CAPTION_PAD_BOTTOM),
        ] {
            assert!((found - f64::from(wanted)).abs() <= 0.5, "{what}: {found}, the core declares {wanted}");
        }
    }

}
