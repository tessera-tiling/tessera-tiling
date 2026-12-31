// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts of every page in every shipped language, at both widths of the window.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, change_language, wait_until_still};
use tessera_i18n::Localizer;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::{Platform, SectionId};
use tessera_ui_test_support::conformance::{SWEPT_WIDTHS, SessionState, swept_session};

/// The folds that hide a text of their page while they are closed.
const FOLDS: [&str; 4] = [
    "settings-box-",
    "diag-recovery",
    "diag-log",
    "about-license-toggle",
];

fn open_folds(open: &OpenWindow) {
    for fold in FOLDS {
        if open.root.text_of(fold, "collapsed").as_deref() == Some("true") {
            open.click(fold, "open the fold");
        }
    }
}

/// The chords whose second key is on another line than the first one. A key is a text over the
/// rectangle of its cap, and the keys of a chord stand in one row or flow.
fn split_chords(open: &OpenWindow) -> Vec<String> {
    let dump = open.root.tree_dump().expect("the window's tree");
    let lines: Vec<Vec<&str>> = dump
        .lines()
        .map(|line| line.split('\t').collect())
        .collect();
    let depth = |at: usize| -> usize { lines[at][0].parse().expect("a depth") };
    let class = |at: usize| lines[at][1].split("_QML").next().unwrap_or_default();
    let group = |cap: usize| {
        let mut below = depth(cap);
        (0..cap).rev().find(|above| {
            let holds = depth(*above) < below;
            below = below.min(depth(*above));
            holds && class(*above) != "QQuickLoader"
        })
    };
    let mut chords: Vec<(usize, Vec<usize>)> = Vec::new();
    for at in 0..lines.len() {
        let Some(group) = group(at) else { continue };
        let hinted = lines[group][2].ends_with("-hint-more")
            && lines
                .get(at + 1)
                .is_some_and(|next| next[1].starts_with("QQuickRectangle"));
        if class(at) != "Keycap" && !hinted {
            continue;
        }
        match chords.iter_mut().find(|(known, _)| *known == group) {
            Some((_, caps)) => caps.push(at),
            None => chords.push((group, vec![at])),
        }
    }
    let number = |at: usize, field: usize| -> f64 { lines[at][field].parse().expect("a number") };
    let middle = |at: usize| number(at, 4) + number(at, 6) / 2.0;
    chords
        .iter()
        .filter_map(|(_, caps)| match caps.as_slice() {
            [first, second, ..]
                if (middle(*first) - middle(*second)).abs() > number(*first, 6) / 2.0 =>
            {
                let keys: Vec<_> = caps.iter().map(|cap| lines[*cap][7]).collect();
                Some(format!("the chord {keys:?} breaks after its first key"))
            }
            _ => None,
        })
        .collect()
}

/// What is wrong with the texts of the page of `section` and with its name around the page.
fn faults(open: &OpenWindow, section: SectionId, name: &str) -> Vec<String> {
    let row = open.show(section);
    open_folds(open);
    wait_until_still(open.root);
    // An application can have any name: its label shortens it to keep the row in the page.
    let app = |text: &String| text.contains("in areas-window-app-");
    let cut = open.root.cut_items().expect("the root is a window");
    let mut faults: Vec<_> = cut
        .into_iter()
        .chain(open.root.overflowing_texts())
        .filter(|text| !app(text))
        .map(|text| format!("cut: {text}"))
        .chain(split_chords(open))
        .collect();
    let list = if open.text("preferences", "compact") == "true" {
        ("section-choice".to_owned(), "displayText")
    } else {
        (format!("section-{row}-title"), "text")
    };
    for (place, property) in [("page-title".to_owned(), "text"), list] {
        let shown = open.text(&place, property);
        if shown != name {
            faults.push(format!("{place} says {shown:?}, not {name:?}"));
        }
    }
    faults
}

/// Checks the pages of `sections` in an open window, `width` wide, in every shipped language, with
/// their folds open: no text is shortened or wider than its room, the keys of a chord stand on one
/// line, and the header and the list of the pages give the page its whole name.
pub fn assert_whole_texts(open: &OpenWindow, width: u32, sections: &[SectionId]) {
    assert!(
        open.root
            .set_text("preferences", "fixedWidth", &width.to_string())
    );
    let mut wrong = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        change_language(&open.services, &(open.services.snapshot)(), locale);
        let words = Localizer::with_locale(locale);
        for section in sections {
            let found = faults(open, *section, &section.title(&words));
            wrong.extend(
                found
                    .into_iter()
                    .map(|fault| format!("{locale}, {section:?}: {fault}")),
            );
        }
    }
    assert!(wrong.is_empty(), "at {width}:\n{}", wrong.join("\n"));
}

fn check(width: u32) {
    let (model, windows) = swept_session(SessionState::Populated, Platform::Linux);
    let open = OpenWindow::builder()
        .locale("en")
        .model(model)
        .windows(OpenWindows::Listed(windows))
        .open();
    let sections: Vec<_> = open
        .state
        .pages()
        .into_iter()
        .map(|page| page.section)
        .collect();
    assert_whole_texts(&open, width, &sections);
}

// One window for each test: `Ui` holds the form of one window, as the program shows only one.
crate::support::qt_tests! {
    fn every_text_is_whole_in_every_language_in_the_narrow_window() {
        check(SWEPT_WIDTHS[0]);
    }

    fn every_text_is_whole_in_every_language_in_the_wide_window() {
        check(SWEPT_WIDTHS[1]);
    }
}
