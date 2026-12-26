// SPDX-License-Identifier: GPL-3.0-or-later
//! Width and header checks shared by the long locales.

use super::{check_pages, window};
use crate::support;
use tessera_ui::SectionId;

// The two pages without an expansion share a window.
pub(super) const SESSION_LAYOUTS: &[SectionId] = &[SectionId::Session, SectionId::Layouts];
pub(super) const RULES: &[SectionId] = &[SectionId::Rules];
pub(super) const SHORTCUTS: &[SectionId] = &[SectionId::Shortcuts];
pub(super) const ABOUT: &[SectionId] = &[SectionId::About];

pub(super) fn fixed_width(locale: &'static str, sections: &[SectionId]) {
    let open = window(locale);
    let width = || open.root.text_of("preferences", "width");
    let fixed = width().expect("the window has a width");
    check_pages(&open, sections, |page| {
        let cut = open.root.cut_items().expect("the root is a window");
        // Application names may be arbitrary identifiers. Their labels explicitly
        // elide those values to keep the row within the fixed width.
        let unexpected: Vec<_> = cut
            .iter()
            .filter(|item| !item.contains("in areas-window-app-"))
            .collect();
        assert!(
            unexpected.is_empty(),
            "{locale}, {page}, at {fixed} px:\n{}",
            unexpected
                .iter()
                .map(|item| item.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert_eq!(width().as_deref(), Some(fixed.as_str()), "{locale}, {page}");
    });
}

pub(super) fn compact_header(locale: &'static str, sections: &[SectionId]) {
    let open = window(locale);
    assert!(open.root.set_text("preferences", "compactWidth", "2000"));
    support::settle();
    let at = |property: &str| open.root.text_of("page-header", property);
    let number = |property: &str| -> f64 { at(property).unwrap().parse().unwrap() };
    let inset: f64 = open
        .root
        .text_of("preferences", "pageInset")
        .unwrap()
        .parse()
        .unwrap();
    // The compact relayout of a window under load can come after the fixed settle.
    support::until(|| (number("x") - inset).abs() < 0.5);
    let column: f64 = open
        .root
        .text_of("page-column", "width")
        .unwrap()
        .parse()
        .unwrap();
    // The prototype's compact page uses 16 px above the header and the compact inset at its sides.
    let (left, right) = (number("x"), column - number("x") - number("width"));
    assert!(
        (left - inset).abs() < 0.5 && (right - inset).abs() < 0.5,
        "{locale}: left margin {left}, right margin {right}, the tree gives {inset}"
    );
    assert!(
        (number("y") - 16.0).abs() < 0.5,
        "{locale}: top margin {}, expected 16 px",
        number("y")
    );
    check_pages(&open, sections, |page| {
        assert_eq!(
            open.root.text_of("page-title", "truncated").as_deref(),
            Some("false"),
            "{locale}, {page}: the compact title is cut"
        );
    });
}
