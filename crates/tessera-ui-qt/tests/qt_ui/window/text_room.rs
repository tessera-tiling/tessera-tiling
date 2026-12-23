// SPDX-License-Identifier: GPL-3.0-or-later
//! Every text of a page of the Preferences window has room of its own: it has a size, it stays
//! inside the page, and it covers no other text. `PanelLayout.qml` gives a place only to an item
//! that names a node of the page, so a part it does not know shows here, whatever the page.

use crate::support;
use crate::support::fixtures::{OpenWindow, PANEL, Probe, wait_until_still};
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui::{Platform, SectionId};
use tessera_ui_test_support::conformance::{SWEPT_WIDTHS, SessionState, swept_session};

/// KDE's recorder lies under the key caps with no opacity: its text is not drawn.
const NOT_DRAWN: &str = "shortcuts-recorder-";

/// One text the page draws: what it says and its place, as `x, y, width, height`.
struct Text {
    says: String,
    rect: [f64; 4],
}

/// The page's own place and the texts drawn in it, from the dump of the window.
fn texts(open: &OpenWindow) -> ([f64; 4], Vec<Text>) {
    let dump = open.root.tree_dump().expect("the window's tree");
    let mut page = None;
    let mut hidden = None;
    let mut found = Vec::new();
    for line in dump.lines() {
        let field: Vec<&str> = line.split('\t').collect();
        let number = |at: usize| -> f64 { field[at].parse().expect("a number") };
        let (depth, class, name) = (number(0), field[1], field[2]);
        let rect = [number(3), number(4), number(5), number(6)];
        match page {
            None if name == PANEL => page = Some((depth, rect)),
            None => continue,
            Some((panel, _)) if depth <= panel => break,
            Some(_) => {}
        }
        if hidden.is_some_and(|over| depth > over) {
            continue;
        }
        hidden = name.starts_with(NOT_DRAWN).then_some(depth);
        let text = ["QQuickText", "Label", "Heading"]
            .iter()
            .any(|kind| class == *kind || class.starts_with(&format!("{kind}_")))
            || class == "QQuickLabel";
        if text && !field[7].trim().is_empty() {
            found.push(Text {
                says: format!("{name} {:?}", field[7]),
                rect,
            });
        }
    }
    (page.expect("the window shows a page").1, found)
}

/// How far `a` and `b` lie over each other, on the shorter side.
fn overlap(a: [f64; 4], b: [f64; 4]) -> f64 {
    let shared = |at: usize| (a[at] + a[at + 2]).min(b[at] + b[at + 2]) - a[at].max(b[at]);
    shared(0).min(shared(1))
}

/// Every text of the page shown that has no size, leaves the page or lies over another one.
fn without_room(open: &OpenWindow, at: &str) -> Vec<String> {
    wait_until_still(open.root);
    let (page, texts) = texts(open);
    assert!(!texts.is_empty(), "{at}: the page draws no text");
    let mut wrong = Vec::new();
    for (index, Text { says, rect }) in texts.iter().enumerate() {
        if rect[2] <= 0.0 || rect[3] <= 0.0 {
            wrong.push(format!("{at}: {says} has no size: {rect:?}"));
            continue;
        }
        if rect[0] < page[0] - 1.0 || rect[0] + rect[2] > page[0] + page[2] + 1.0 {
            wrong.push(format!(
                "{at}: {says} leaves the page: {rect:?} in {page:?}"
            ));
        }
        for other in &texts[index + 1..] {
            // A line box can reach into the next one by the rounding of its font.
            if overlap(*rect, other.rect) > 2.0 {
                wrong.push(format!(
                    "{at}: {says} at {rect:?} lies over {} at {:?}",
                    other.says, other.rect
                ));
            }
        }
    }
    wrong
}

crate::support::qt_tests! {
    fn every_text_of_a_page_has_room_of_its_own() {
        let mut wrong = Vec::new();
        for width in SWEPT_WIDTHS {
            let (model, windows) = swept_session(SessionState::Populated, Platform::Linux);
            let open = OpenWindow::builder()
                .locale("en")
                .model(model)
                .windows(OpenWindows::Listed(windows))
                .open();
            assert!(open.root.set_text("preferences", "fixedWidth", &width.to_string()));
            for section in SECTIONS {
                open.show(section.id);
                wrong.extend(without_room(&open, &format!("{:?} at {width}", section.id)));
            }
            open.show(SectionId::Rules);
            open.click("rules-new", "the page offers a new rule");
            wrong.extend(without_room(&open, &format!("the rule editor at {width}")));
            assert!(open.root.emit("rules-editor", "rejected"), "Escape closes the editor");
            support::settle();
            open.click("rules-exceptions-remove-0", "a rule can be removed");
            wrong.extend(without_room(&open, &format!("a removed rule at {width}")));
        }
        assert!(wrong.is_empty(), "{} texts:\n{}", wrong.len(), wrong.join("\n"));
    }
}
