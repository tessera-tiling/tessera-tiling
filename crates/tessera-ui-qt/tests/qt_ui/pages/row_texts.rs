// SPDX-License-Identifier: GPL-3.0-or-later
//! Two rows with a name, a date, controls and the line of a shortcut, as the Window sessions page
//! lists its sessions.
//! The words are German, the longest that the page has. A text that breaks into more lines makes
//! its row higher: it runs neither into the next row nor behind a control.
//!
//! The section is registered for the whole process, so the test runs in a child of its own.

use std::rc::Rc;
use std::sync::Arc;

use crate::support::fixtures::{AppliedScheme, OpenWindow, Probe, QmlProbe};
use crate::support::{self, rerun};
use tessera_i18n::ids;
use tessera_ui::SectionId;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{
    ContributedSection, NavGroup, SectionAnchors, SectionDescriptor,
};
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::{RowsError, entry_row, form_row, group_card};
use tessera_ui::preferences::pages::shell;
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{
    Level, Look, NodeKind, NodeState, TagTone, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_qt::platform::shim;

static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "row-texts",
    title_id: ids::UI_TAB_APPLICATION,
    heading_id: None,
    header_description_id: ids::UI_HEADER_DESC_APPLICATION,
    icon_name: "",
    glyph: None,
    group: NavGroup::Contributed(ids::UI_SECTION_INTEGRATION),
    anchors: SectionAnchors::Controls(&[]),
    requires: None,
    offered: |_| true,
};

static SECTIONS: [&SectionDescriptor; 1] = [&DESCRIPTOR];

const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// Set in the child run of the test.
const CHILD: &str = "TESSERA_QT_ROW_TEXTS_CHILD";

/// The key and the name of each session.
const ROWS: [(&str, &str); 2] = [
    (
        "long",
        "Planung am Montag mit dem Entwurfsteam und den Kunden für das nächste gemeinsame Projekt und die langfristige Zusammenarbeit",
    ),
    ("short", "work"),
];

const TEXTS: [&str; 2] = ["name", "details"];
const CONTROLS: [&str; 6] = [
    "open",
    "rename",
    "delete",
    // The line of the shortcut, among the texts.
    "recorder-label",
    "recorder",
    "remove",
];

/// The inks of the two states, and that of a failure on the window alone.
const STATE_INKS: &str = r#"import QtQuick
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera
Window {
    visible: true
    Item {
        objectName: "inks"
        property color failed: Translation.stateText(Kirigami.Theme.negativeTextColor)
        property color done: Translation.stateText(Translation.colorSuccess)
        property color failedOnWindow: Translation.stateText(Kirigami.Theme.negativeTextColor, Kirigami.Theme.backgroundColor)
    }
}
"#;

fn session(card: &NodeId, key: &str, name: &str) -> TreeNode {
    let row = card.keyed("row", key);
    let words = |text: &str| TextRef::verbatim(text.to_owned());
    let (copy, controls) = (row.child("copy"), row.child("controls"));
    let button = |parent: &NodeId, part: &'static str, text: &str| {
        TreeNode::new(parent.child(part), NodeKind::Button).with_text(words(text))
    };
    let shortcut = copy.child("shortcut");
    let recorder = TreeNode::new(shortcut.child("recorder"), NodeKind::ShortcutRecorder)
        .with_text(words("Ändern"))
        .with_accessible_name(words("Ändern"))
        .with_state(NodeState::Text("<Control><Shift>F9".to_owned()));
    let line = |id: &NodeId, parts: Vec<TreeNode>| {
        TreeNode::new(id.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::OptionColumn),
                wrap: true,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_children(parts)
    };
    let remove = button(&shortcut, "remove", "Entfernen");
    let buttons = [
        ("open", "Öffnen"),
        ("rename", "Umbenennen"),
        ("delete", "Löschen"),
    ];
    let buttons = buttons.map(|(part, text)| button(&controls, part, text));
    let texts = [
        TreeNode::new(copy.child("name"), NodeKind::Info).with_text(words(name)),
        TreeNode::new(copy.child("details"), NodeKind::Note)
            .with_text(words("2 Fenster · gespeichert am 2026-12-23 17:32")),
        line(&shortcut, vec![recorder, remove]),
    ];
    let mut session = form_row(row, texts, [line(&controls, buttons.into())]);
    session.layout.compact = Compact::Stack;
    session
}

struct Page(Tree);

impl PreferencesPage for Page {
    fn section(&self) -> SectionId {
        SECTION
    }
    fn tree(&self) -> &Tree {
        &self.0
    }
    fn handle_event(&mut self, _: &NodeId, _: Edit) -> Option<Vec<PageEffect>> {
        None
    }
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
    fn session_changed(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
}

struct Section;

impl SectionContribution for Section {
    fn section(&self) -> SectionId {
        SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        let page = content.child("row-texts");
        let list = page.child("sessions");
        let rows = ROWS.map(|(key, name)| session(&list.child("card"), key, name));
        let mut rows = Vec::from(rows);
        if std::env::var(CHILD).as_deref() == Ok("report") {
            let entry = list.child("card").keyed("entry", "0");
            let app = TreeNode::new(entry.child("copy").child("app"), NodeKind::Info)
                .with_text(TextRef::verbatim("Editor".to_owned()));
            let outcome = TreeNode::new(entry.child("outcome"), NodeKind::Info)
                .with_text(TextRef::verbatim("Restored".to_owned()))
                .with_look(Look::Tag(TagTone::Muted));
            let open = list.child("card").keyed("row", "windows");
            let title = TreeNode::new(open.child("copy").child("title"), NodeKind::Info)
                .with_text(TextRef::verbatim("Open windows".to_owned()));
            let choose = TreeNode::new(open.child("choose"), NodeKind::Button)
                .with_text(TextRef::verbatim("Choose windows".to_owned()));
            rows = vec![
                form_row(entry, [app], [outcome]),
                form_row(open, [title], [choose]),
            ];
        }
        if std::env::var(CHILD).as_deref() == Ok("levels") {
            let row = list.child("card").keyed("row", "levels");
            let line = |name: &'static str, kind| {
                TreeNode::new(row.child("copy").child(name), kind)
                    .with_text(TextRef::verbatim(name.to_owned()))
            };
            let texts = [
                line("name", NodeKind::Info),
                line("failed", NodeKind::Note).with_level(Level::Failure),
                line("done", NodeKind::Note).with_level(Level::Success),
            ];
            rows = vec![form_row(row, texts, [])];
        }
        if std::env::var(CHILD).as_deref() == Ok("entry") {
            let row = list.child("card").keyed("row", "key");
            let copy = row.child("copy");
            let part = |id: NodeId, kind, text: &str| {
                TreeNode::new(id, kind).with_text(TextRef::verbatim(text.to_owned()))
            };
            let line = copy.child("controls");
            let field = TreeNode::new(line.child("field"), NodeKind::TextField)
                .with_state(NodeState::Text("a pasted key ".repeat(20)));
            rows = vec![entry_row(
                row,
                part(copy.child("title"), NodeKind::Info, "License key"),
                field,
                part(line.child("activate"), NodeKind::Button, "Activate"),
                [part(copy.child("note"), NodeKind::Note, "Works offline.")],
            )];
        }
        let root = TreeNode::new(page, NodeKind::Group).with_child(group_card(
            list,
            Some(TextRef::new(ids::UI_SECTION_ACTIONS)),
            rows,
        ));
        let tree = Tree::new(shell::headed(root, SECTION, &snapshot(), None));
        Ok(Box::new(Page(tree.expect("the page is a tree"))))
    }
}

crate::support::qt_tests! {
    fn the_application_and_its_result_are_drawn_together() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::the_application_and_its_result_are_drawn_together");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "report".as_ref())], &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).expect("the child registers the section once");
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let drawn = DrawnValues::for_design(Design::Kde);
        let open = OpenWindow::builder().sections(sections).drawn(drawn).open();
        open.show(SECTION);
        support::settle();
        for (part, expected) in [("app", "Editor:"), ("outcome", "Restored")] {
            let name = format!("settings-row-0-{part}");
            assert_eq!(open.root.text_of(&name, "text").as_deref(), Some(expected));
            assert_eq!(open.root.text_of(&name, "visible").as_deref(), Some("true"));
        }
        // In the narrow window what stands beside a text goes under it, at its start.
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        support::settle();
        for (text, beside) in [("0-app", "0-outcome"), ("windows-title", "windows-choose")] {
            let rect = |part: &str| {
                let name = format!("settings-row-{part}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("{name} is not drawn"))
            };
            let ([x, y, _, h], [left, top, ..]) = (rect(text), rect(beside));
            assert!((left - x).abs() <= 1.0, "{beside} starts at {left}, {text} at {x}");
            assert!((top - y - h - 4.0).abs() <= 1.0, "{beside} is {} under {text}", top - y - h);
        }
    }

    /// A line that reports a failure or a success takes the ink that reads on the window and on
    /// the card, also in a scheme where the card is the harder ground.
    fn the_state_of_a_line_reads_on_the_card() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::the_state_of_a_line_reads_on_the_card");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "levels".as_ref())], &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).expect("the child registers the section once");
        let _scheme = AppliedScheme::new(true);
        shim::set_window_background((0, 0, 0));
        support::settle();
        let [failed, done] = {
            let probe = QmlProbe::write_file("StateInks.qml", STATE_INKS);
            let open = OpenWindow::builder().open_at(&probe.url);
            let read = |name| open.text("inks", name);
            assert_ne!(read("failed"), read("failedOnWindow"), "the scheme tells the grounds apart");
            assert_ne!(read("failed"), read("done"));
            ["failed", "done"].map(read)
        };
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        support::settle();
        for (part, ink) in [("failed", failed), ("done", done)] {
            assert_eq!(open.text(&format!("settings-row-levels-{part}"), "color"), ink, "{part}");
        }
    }

    /// The row that asks for the licence key is no row of form columns: at both widths its label
    /// stands above the field, the button ends the line of the field, and the text is under both.
    fn an_entry_row_keeps_its_label_above_the_field() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::an_entry_row_keeps_its_label_above_the_field");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "entry".as_ref())], &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).expect("the child registers the section once");
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let drawn = DrawnValues::for_design(Design::Kde);
        let open = OpenWindow::builder().sections(sections).drawn(drawn).open();
        open.show(SECTION);
        for width in ["1120", "430"] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            let rect = |part: &str| {
                let name = format!("settings-row-key{part}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("{width} px: {name} is not drawn"))
            };
            let [row_x, _, row_w, _] = rect("");
            let [x, y, _, h] = rect("-title");
            let [field_x, field_y, field_w, field_h] = rect("-field");
            let [button_x, button_y, button_w, _] = rect("-activate");
            let [note_x, note_y, ..] = rect("-note");
            assert!((field_x - x).abs() <= 1.0 && (note_x - x).abs() <= 1.0, "{width} px: the field and notes must start under the label: {x}, {field_x}, {note_x}");
            assert!(field_y >= y + h && note_y >= field_y + field_h, "{width} px: {y}, {field_y}, {note_y}");
            assert!(button_y < field_y + field_h, "{width} px: the button stands beside the field");
            assert!((button_x - field_x - field_w - 8.0).abs() <= 1.0, "{width} px: {button_x} after {field_x} + {field_w}");
            // The line ends as far from the edge of the row as it starts.
            let end = row_x + row_w - button_x - button_w;
            assert!((end - (x - row_x)).abs() <= 1.0, "{width} px: {end} after the button");
        }
    }

    /// At the width the window opens with, the long name takes three lines or more beside the
    /// controls. In a narrow form the shortcut wraps and stays in its row. On a small screen the
    /// texts have the whole line, and the controls stand under them.
    fn a_text_of_many_lines_stays_out_of_the_next_row_and_of_the_controls() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::a_text_of_many_lines_stays_out_of_the_next_row_and_of_the_controls");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).expect("the child registers the section once");
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        let mut wrong = Vec::new();
        for width in ["1120", "700", "640"] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            let bounds = |key: &str, part: &str| {
                let name = format!("settings-row-{key}{part}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("{width} px: {name} is not drawn"))
            };
            let drawn = || {
                ROWS.map(|(key, _)| {
                    let parts = TEXTS.iter().chain(&CONTROLS);
                    parts.map(|part| ((key, *part), bounds(key, &format!("-{part}")))).collect::<Vec<_>>()
                })
                .concat()
            };
            let faults = || {
                let parts = drawn();
                let mut faults = Vec::new();
                for (place, (one, [x, y, w, h])) in parts.iter().enumerate() {
                    let [start, top, wide, high] = bounds(one.0, "");
                    let across = *x < start || x + w > start + wide;
                    if across || *y < top || y + h > top + high || *w <= 0.0 || *h <= 0.0 {
                        faults.push(format!("{width} px: {one:?} leaves its row"));
                    }
                    for (other, [left, above, wide, tall]) in &parts[..place] {
                        if *x < left + wide && *left < x + w && *y < above + tall && *above < y + h {
                            faults.push(format!("{width} px: {one:?} covers {other:?}"));
                        }
                    }
                }
                faults
            };
            support::until(|| faults().is_empty());
            wrong.extend(faults());
            let [_, _, _, lines] = bounds("long", "-name");
            let [_, _, _, one_line] = bounds("short", "-name");
            if width != "640" {
                assert!(lines > 2.5 * one_line, "the name has fewer than three lines: {lines} of {one_line}");
                // The list is a form: the names end where its second column starts, and the
                // controls and the other texts start there.
                for (key, _) in ROWS {
                    let [x, _, w, _] = bounds(key, "");
                    let column = x + w * 0.4;
                    let [name_x, _, name_w, _] = bounds(key, "-name");
                    let [open_x, ..] = bounds(key, "-open");
                    let [details_x, ..] = bounds(key, "-details");
                    assert!((open_x - column).abs() <= 24.0, "{key}: the controls start at {open_x}, the column at {column}");
                    assert!((details_x - open_x).abs() <= 1.0, "{key}: the date starts at {details_x}, the controls at {open_x}");
                    assert!(name_x + name_w <= open_x, "{key}: the name runs into the controls");
                }
            } else {
                for (key, _) in ROWS {
                    let [_, y, _, h] = bounds(key, "-details");
                    for part in CONTROLS {
                        if bounds(key, &format!("-{part}"))[1] < y + h {
                            wrong.push(format!("{width} px: {part} of {key} is not under the texts"));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
