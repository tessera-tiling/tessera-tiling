// SPDX-License-Identifier: GPL-3.0-or-later
//! A form row of a contributed page that records a shortcut of its own: the recorder, the button
//! that takes a held shortcut away and the refusal of the system. The controls stand at the end of
//! the first row and under the name in the second, as the Window sessions page draws them; the
//! refusal is the last text of both.
//!
//! The section is registered for the whole process, so the test runs in a child of its own.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use crate::support::fixtures::{OpenWindow, Probe};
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
use tessera_ui::preferences::pages::rows::{RowsError, form_row, group_card};
use tessera_ui::preferences::pages::shell;
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec};
use tessera_ui::toolkit::names::Spacing;

static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "recorded-row",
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
const CHILD: &str = "TESSERA_QT_RECORDED_ROW_CHILD";

/// What the system said about the shortcut of the row.
const REFUSED: &str = "The system refused this shortcut.";

/// `Qt::Key` and `Qt::KeyboardModifiers` values (`qnamespace.h`).
const KEY_ESCAPE: i32 = 0x0100_0000;
const KEY_K: i32 = 0x4b;
const KEY_SPACE: i32 = 0x20;
const CONTROL: i32 = 0x0400_0000;
const ALT: i32 = 0x0800_0000;

thread_local! {
    /// What the reader did to the nodes of the page, as the page heard it.
    static HEARD: RefCell<Vec<(String, Edit)>> = const { RefCell::new(Vec::new()) };
    /// The recordings the reader started and stopped.
    static TOGGLES: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    /// Whether the page opens with the session row recording.
    static OPENS_RECORDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The key of the row with the shortcut in its controls, and of the one with it under the name.
const ROWS: [&str; 2] = ["recorded", "session"];

/// The group of the row `key` that holds the recorder.
fn line_id(content: &NodeId, key: &str) -> NodeId {
    let card = content
        .child("recorded-row")
        .child("sessions")
        .child("card");
    let row = card.keyed("row", key);
    if key == ROWS[0] {
        row.child("controls")
    } else {
        row.child("copy").child("shortcut")
    }
}

/// The page while the row `holder` holds `held`; empty for no shortcut.
fn tree(
    content: &NodeId,
    model: &PreferencesModel,
    holder: &str,
    held: &str,
    recording: Option<&str>,
) -> Tree {
    let page = content.child("recorded-row");
    let rows = ROWS.map(|key| {
        let held = if key == holder { held } else { "" };
        session(content, key, held, recording == Some(key))
    });
    let root = TreeNode::new(page.clone(), NodeKind::Group).with_child(group_card(
        page.child("sessions"),
        Some(TextRef::new(ids::UI_SECTION_ACTIONS)),
        Vec::from(rows),
    ));
    Tree::new(shell::headed(root, SECTION, model, None)).expect("the page is a tree")
}

fn session(content: &NodeId, key: &str, held: &str, recording: bool) -> TreeNode {
    let card = content
        .child("recorded-row")
        .child("sessions")
        .child("card");
    let row = card.keyed("row", key);
    let controls = line_id(content, key);
    let words = |text: &str| TextRef::verbatim(text.to_owned());
    let remove = (!held.is_empty()).then(|| {
        TreeNode::new(controls.child("remove"), NodeKind::Button)
            .with_text(words("Remove"))
            .with_accessible_name(words("Remove the shortcut for Morning"))
    });
    let across = |id: NodeId| {
        TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::OptionColumn),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
    };
    let saved = held == "<Control>F9";
    let mut recorder = TreeNode::new(controls.child("recorder"), NodeKind::ShortcutRecorder)
        .with_text(words("Change"))
        .with_accessible_name(words("Change"))
        .with_recording(recording)
        .with_state(NodeState::Text(held.to_owned()));
    if saved {
        recorder = recorder.with_shortcut_action(words("Change"));
        recorder.description = Some(words("Ctrl+F9"));
    }
    let line = across(controls.clone())
        // As the core does: the caps leave while the row records, so the line is drawn anew.
        .with_children((saved && !recording).then(|| {
            TreeNode::new(controls.child("keys"), NodeKind::Info).with_text(words("Ctrl+F9"))
        }))
        .with_child(recorder)
        .with_children(remove);
    let refused = TreeNode::new(row.child("copy").child("refused"), NodeKind::Note)
        .with_text(words(REFUSED))
        .with_level(Level::Failure);
    let name = TreeNode::new(row.child("copy").child("name"), NodeKind::Info);
    let name = name.with_text(words("Morning"));
    let mut session = if key == ROWS[0] {
        form_row(row, [name, refused], [line])
    } else {
        let buttons = row.child("controls");
        let button = |part: &'static str| {
            TreeNode::new(buttons.child(part), NodeKind::Button).with_text(words(part))
        };
        let buttons =
            across(buttons.clone()).with_children(["open", "rename", "delete"].map(button));
        form_row(row, [name, line, refused], [buttons])
    };
    session.layout.compact = Compact::Stack;
    session
}

struct Page {
    content: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    tree: Tree,
    holder: &'static str,
    held: String,
}

impl PreferencesPage for Page {
    fn section(&self) -> SectionId {
        SECTION
    }
    fn tree(&self) -> &Tree {
        &self.tree
    }
    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        let holder = ROWS.into_iter().find(|key| {
            node.to_string()
                .starts_with(&line_id(&self.content, key).to_string())
        })?;
        let recording = (input == Edit::Toggle(true)).then_some(holder);
        // A toggle only moves the recording; an edit moves the shortcut.
        if let Edit::Toggle(on) = input {
            TOGGLES.with_borrow_mut(|toggles| toggles.push(on));
        } else {
            self.holder = holder;
            self.held = match &input {
                Edit::Text(keys) => keys.clone(),
                _ => String::new(),
            };
            HEARD.with_borrow_mut(|heard| heard.push((node.to_string(), input)));
        }
        let model = (self.snapshot)();
        self.tree = tree(&self.content, &model, self.holder, &self.held, recording);
        Some(vec![PageEffect::Realize])
    }
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
    fn session_changed(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
}

struct Section(&'static str);

impl SectionContribution for Section {
    fn section(&self) -> SectionId {
        SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(Page {
            tree: tree(
                &content,
                &snapshot(),
                "session",
                self.0,
                OPENS_RECORDING.get().then_some("session"),
            ),
            holder: "session",
            held: self.0.to_owned(),
            content,
            snapshot,
        }))
    }
}

/// Asks that every text the core declares in the two rows is drawn under the node id it has in the
/// tree, by which `PanelLayout` places it; `expected` is their number.
fn assert_texts_carry_their_node_id(open: &OpenWindow, expected: usize) {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let texts: Vec<(&str, NodeId)> = {
        let app = open.app();
        let controller = app.controller();
        let page = controller.page().expect("the page is open");
        let of_row = |key: &'static str| {
            let card = content
                .child("recorded-row")
                .child("sessions")
                .child("card");
            let row = card.keyed("row", key);
            let texts = page.tree().nodes().filter(move |node| {
                matches!(node.kind, NodeKind::Info | NodeKind::Note) && node.id.is_under(&row)
            });
            texts.map(move |node| (key, node.id.clone()))
        };
        ROWS.into_iter().flat_map(of_row).collect()
    };
    assert_eq!(texts.len(), expected, "the texts the rows declare");
    for (key, id) in texts {
        let part = id.name().expect("a text of a row has a name");
        let drawn = open.text(&format!("settings-row-{key}-{part}"), "nodeId");
        assert_eq!(drawn, id.to_string(), "the text {part} of the row {key}");
    }
}

crate::support::qt_tests! {
    fn saved_session_shows_keys_once_and_names_the_change_button() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::saved_session_shows_keys_once_and_names_the_change_button");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]);
            assert!(status.success(), "{name}: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).unwrap();
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section("<Control>F9"))];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        support::settle();
        let recorder = "settings-row-session-recorder";
        assert_eq!(open.text("settings-row-session-keys", "text"), "Ctrl+F9");
        // KDE's button inside the recorder takes the focus, so it reads the same.
        for part in [recorder, "settings-row-session-recorder-action"] {
            assert_eq!(open.root.accessible_name(part).as_deref(), Some("Change"));
            assert_eq!(open.root.accessible_description(part).as_deref(), Some("Ctrl+F9"));
        }
        assert_eq!(open.text("settings-row-session-recorder-label", "visible"), "false");
        assert_eq!(open.text("settings-row-session-recorder-action", "text"), "Change");
        assert!(open.root.item_rect("settings-row-session-remove").is_some());
        // The name and the refusal of each row, and the keys of the saved one.
        assert_texts_carry_their_node_id(&open, 5);
    }

    /// The recording the core declares is the one KDE's button shows, with no press.
    fn a_form_row_the_core_marks_as_recording_listens() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::a_form_row_the_core_marks_as_recording_listens");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]);
            assert!(status.success(), "{name}: {status}");
            return;
        }
        OPENS_RECORDING.set(true);
        tessera_ui::register_sections(&SECTIONS).unwrap();
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section("<Control>F9"))];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        let button = "settings-row-session-recorder-action";
        assert!(support::until(|| open.text(button, "checked") == "true"));
    }

    /// The redraw that starts a recording replaces the control and stops nothing; a focus that
    /// leaves the new control stops it.
    fn a_replaced_recorder_stops_nothing_and_a_blur_stops_the_recording() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::a_replaced_recorder_stops_nothing_and_a_blur_stops_the_recording");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]);
            assert!(status.success(), "{name}: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).unwrap();
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section("<Control>F9"))];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        support::settle();
        let button = "settings-row-session-recorder-action";
        // A property only this object holds: a control drawn anew does not have it. Qt answers
        // `false` for a property the type does not declare, and keeps it all the same.
        let (control, mark) = ("settings-row-session-recorder", "firstControl");
        open.root.set_text(control, mark, "yes");
        assert_eq!(open.root.text_of(control, mark).as_deref(), Some("yes"));
        assert!(open.root.set_text(button, "checked", "true"));
        support::settle();
        assert!(open.root.item_rect("settings-row-session-keys").is_none(), "the line is drawn anew");
        assert_eq!(open.root.text_of(control, mark), None, "the recorder is replaced");
        assert_eq!(TOGGLES.with_borrow(Vec::clone), [true]);
        assert_eq!(open.text(button, "checked"), "true");

        assert!(open.root.emit("settings-row-session-open", "forceActiveFocus"));
        assert!(support::until(|| open.text(button, "checked") == "false"));
        // The control reports once the redraw is over.
        support::settle();
        assert_eq!(TOGGLES.with_borrow(Vec::clone), [true, false]);
    }

    /// A shortcut a row holds is recorded there: Escape records nothing, a combination reaches the
    /// page and is shown, Space records again after each recording, the refusal covers none of the
    /// controls, and Remove takes the shortcut away.
    fn a_form_row_records_its_shortcut_and_shows_the_refusal() {
        if std::env::var_os(CHILD).is_none() {
            let name = concat!(module_path!(), "::a_form_row_records_its_shortcut_and_shows_the_refusal");
            let status = rerun::rerun_with_env(&["--exact", name], &[(CHILD, "1".as_ref())], &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        tessera_ui::register_sections(&SECTIONS).expect("the child registers the section once");
        let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section(""))];
        let open = OpenWindow::builder().sections(sections).open();
        open.show(SECTION);
        support::settle();
        // The name and the refusal of each row.
        assert_texts_carry_their_node_id(&open, 4);
        for row in ROWS {
            assert!(open.root.set_text("preferences", "fixedWidth", "1120"));
            support::settle();
            let [recorder, label, remove, refused] = ["recorder", "recorder-label", "remove", "refused"]
                .map(|part| format!("settings-row-{row}-{part}"));
            assert_eq!(open.root.type_of(&recorder).as_deref(), Some("KeySequenceItem"));
            assert_eq!(open.root.accessible_name(&recorder).as_deref(), Some("Change"));
            assert_eq!(open.text(&label, "text"), "Change");
            assert_eq!(open.text(&refused, "text"), REFUSED);
            assert!(open.root.item_rect(&remove).is_none(), "nothing to remove yet");

            HEARD.with_borrow_mut(Vec::clear);
            let start = || {
                assert!(open.root.emit(&recorder, "forceActiveFocus"));
                assert!(open.root.emit(&recorder, "startCapturing"));
                assert!(support::until(|| open.text(&recorder, "recording") == "true"));
            };
            let tap = |key: i32, modifiers: i32, text: &str| {
                open.root.press_key("", key, modifiers, text);
                open.root.release_key(key, modifiers);
                support::settle();
            };
            let type_key = |key: i32, modifiers: i32, text: &str| {
                tap(key, modifiers, text);
                assert_eq!(open.text(&recorder, "recording"), "false", "key {key}");
                tap(KEY_SPACE, 0, " ");
                assert!(
                    support::until(|| open.text(&recorder, "recording") == "true"),
                    "key {key}: Space does not record again"
                );
                tap(KEY_ESCAPE, 0, "");
                assert_eq!(open.text(&recorder, "recording"), "false", "Escape after key {key}");
            };
            start();
            type_key(KEY_ESCAPE, 0, "");
            assert_eq!(HEARD.with_borrow(Vec::len), 0, "Escape records nothing");
            assert_eq!(open.text("preferences", "visible"), "true", "Escape ends only the recording");
            use tessera_ui_test_support::conformance::session_recorder::{Gesture, assert_session_recorder};
            let mut saved = String::new();
            assert_session_recorder(|gesture| {
                match gesture {
                    Gesture::Draw => assert!(open.root.item_rect(&recorder).is_some()),
                    Gesture::Press => start(),
                    Gesture::ControlAltK => {
                        type_key(KEY_K, CONTROL | ALT, "k");
                        saved = open.text(&recorder, "keySequence");
                    }
                    Gesture::Escape => {
                        type_key(KEY_ESCAPE, 0, "");
                        assert_eq!(open.text(&recorder, "keySequence"), saved);
                    }
                }
                let held = HEARD.with_borrow(|events| match events.last() {
                    Some((_, Edit::Text(keys))) => keys.clone(),
                    _ => String::new(),
                });
                (open.text(&recorder, "recording") == "true", held)
            });
            let spoken = open.root.accessible_name(&remove);
            assert_eq!(spoken.as_deref(), Some("Remove the shortcut for Morning"));
            let shown = open.text(&recorder, "keySequence");
            assert!(shown.contains('K'), "the recorder shows the combination: {shown:?}");

            for width in ["1120", "430"] {
                assert!(open.root.set_text("preferences", "fixedWidth", width));
                support::settle();
                let bounds = |name: &str| {
                    let rect = open.root.item_rect(name);
                    let rect = rect.unwrap_or_else(|| panic!("{width} px: {name} is not drawn"));
                    assert!(rect[2] > 0.0 && rect[3] > 0.0, "{width} px: {name} has no size: {rect:?}");
                    rect
                };
                let name = format!("settings-row-{row}-name");
                let mut parts = vec![name, label.clone(), recorder.clone(), remove.clone(), refused.clone()];
                if row == ROWS[1] {
                    parts.extend(["open", "rename", "delete"].map(|part| format!("settings-row-{row}-{part}")));
                }
                let placed = || {
                    let [_, top, _, high] = bounds(&format!("settings-row-{row}"));
                    let drawn: Vec<_> = parts.iter().map(|part| bounds(part)).collect();
                    let apart = drawn.iter().enumerate().all(|(place, [x, y, w, h])| {
                        drawn[..place].iter().all(|[left, above, wide, tall]| {
                            x + w <= *left || left + wide <= *x || y + h <= *above || above + tall <= *y
                        })
                    });
                    let held = drawn.iter().all(|[_, y, _, h]| *y >= top && y + h <= top + high);
                    // With the shortcut in the controls the refusal stands under the name, beside them.
                    let [_, below, ..] = bounds(&refused);
                    let under = [&recorder, &remove].into_iter().all(|part| {
                        let [_, above, _, tall] = bounds(part);
                        below >= above + tall
                    });
                    apart && held && (under || row == ROWS[0])
                };
                assert!(
                    support::until(placed),
                    "{width} px: a part of the row {:?} covers another or leaves the row, or the refusal is not under the recorder and Remove: {:?}",
                    bounds(&format!("settings-row-{row}")),
                    parts.iter().map(|part| (part, bounds(part))).collect::<Vec<_>>()
                );
                let delete = "settings-row-session-delete".to_owned();
                for name in [&recorder, &label, &remove, &refused, &delete] {
                    let inside = || {
                        let [x, _, w, _] = bounds(name);
                        x >= 0.0 && x + w <= open.number("preferences", "width")
                    };
                    assert!(support::until(inside), "{width} px: {name} at {:?} leaves the window", bounds(name));
                }
            }

            open.click(&remove, "take the shortcut away");
            assert!(support::until(|| open.root.item_rect(&remove).is_none()), "nothing is left to remove");
            let controls = NodeId::root(Surface::Preferences).child("window").child("content");
            let controls = line_id(&controls, row);
            assert_eq!(
                HEARD.with_borrow(Vec::clone),
                [
                    (controls.child("recorder").to_string(), Edit::Text("<Control><Alt>k".to_owned())),
                    (controls.child("remove").to_string(), Edit::Press),
                ]
            );

            // The release of the key that ends a recording does not start the next one.
            start();
            type_key(KEY_SPACE, CONTROL | ALT, " ");
        }
    }
}
