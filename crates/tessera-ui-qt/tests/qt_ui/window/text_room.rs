// SPDX-License-Identifier: GPL-3.0-or-later
//! Every text and every button of a page of the Preferences window has room of its own: it has a
//! size, it stays inside the page, and it covers no other text or no other button. `PanelLayout.qml` gives a place only to an item
//! that names a node of the page, so a part it does not know shows here, whatever the page.

use crate::support;
use crate::support::fixtures::{OpenWindow, PANEL, wait_until_still};
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui::{Platform, SectionId};
use tessera_ui_test_support::conformance::{SWEPT_WIDTHS, SessionState, swept_session};

/// KDE's recorder lies under the key caps with no opacity: its text is not drawn.
const NOT_DRAWN: &str = "shortcuts-recorder-";

/// What the class of a control ends with, without what QML adds to it.
const BUTTONS: [&str; 5] = ["Button", "Switch", "CheckBox", "ComboBox", "ChoiceBox"];

/// One text or button the page draws: what it says and its place, as `x, y, width, height`.
struct Part {
    says: String,
    button: bool,
    rect: [f64; 4],
}

/// The page's own place and the texts and buttons drawn in it, from the dump of the window.
fn parts(open: &OpenWindow) -> ([f64; 4], Vec<Part>) {
    let dump = open.root.tree_dump().expect("the window's tree");
    let mut page = None;
    let mut hidden = None;
    let mut inside = None;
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
            found.push(Part {
                says: format!("{name} {:?}", field[7]),
                button: false,
                rect,
            });
        }
        // A control can be built of buttons: only the outer one counts.
        if inside.is_some_and(|control| depth > control) {
            continue;
        }
        let kind = class.split("_QML").next().unwrap_or(class);
        let button = BUTTONS.iter().any(|end| kind.ends_with(end));
        inside = button.then_some(depth);
        if button {
            found.push(Part {
                says: format!("the {kind} {name}"),
                button,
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

/// Every text or button of the page shown that has no size, leaves the page or lies over another
/// of its kind.
fn without_room(open: &OpenWindow, at: &str) -> Vec<String> {
    wait_until_still(open.root);
    let (page, parts) = parts(open);
    assert!(
        parts.iter().any(|part| !part.button),
        "{at}: the page draws no text"
    );
    let mut wrong = Vec::new();
    for (index, Part { says, button, rect }) in parts.iter().enumerate() {
        if rect[2] <= 0.0 || rect[3] <= 0.0 {
            wrong.push(format!("{at}: {says} has no size: {rect:?}"));
            continue;
        }
        if rect[0] < page[0] - 1.0 || rect[0] + rect[2] > page[0] + page[2] + 1.0 {
            wrong.push(format!(
                "{at}: {says} leaves the page: {rect:?} in {page:?}"
            ));
        }
        for other in parts[index + 1..]
            .iter()
            .filter(|other| other.button == *button)
        {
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

/// Opens every section of a busy session in a window `width` wide, then the rule editor and the page
/// without its first rule, and names each part that has no room.
fn keeps_the_room_of_its_parts(width: u32) {
    let mut wrong = Vec::new();
    let (model, windows) = swept_session(SessionState::Populated, Platform::Linux);
    let open = OpenWindow::builder()
        .locale("en")
        .model(model)
        .windows(OpenWindows::Listed(windows))
        .open();
    assert!(
        open.root
            .set_text("preferences", "fixedWidth", &width.to_string())
    );
    for section in SECTIONS {
        open.show(section.id);
        wrong.extend(without_room(&open, &format!("{:?} at {width}", section.id)));
    }
    open.show(SectionId::Rules);
    open.click("rules-new", "the page offers a new rule");
    wrong.extend(without_room(&open, &format!("the rule editor at {width}")));
    assert!(
        open.root.emit("rules-editor", "rejected"),
        "Escape closes the editor"
    );
    support::settle();
    open.click("rules-exceptions-remove-0", "a rule can be removed");
    wrong.extend(without_room(&open, &format!("a removed rule at {width}")));
    assert!(
        wrong.is_empty(),
        "{} parts:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

// One window for each test: `Ui` holds the form of one window, as the program shows only one.
crate::support::qt_tests! {
    fn every_text_and_button_of_a_page_has_room_of_its_own_in_the_narrow_window() {
        keeps_the_room_of_its_parts(SWEPT_WIDTHS[0]);
    }

    fn every_text_and_button_of_a_page_has_room_of_its_own_in_the_wide_window() {
        keeps_the_room_of_its_parts(SWEPT_WIDTHS[1]);
    }
}
