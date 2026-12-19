// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt shortcut recorder against the rules of the GTK `ShortcutField` and the preferences'
//! own validation: what a key press while recording means, and that whatever it records is an
//! accelerator `SetShortcut` accepts; and the base combinations of the Shortcuts page, as the
//! tree `tessera-ui` declares them. No Qt starts: key codes and modifier bits are plain
//! numbers, and the rows are the tree's nodes.

use crate::support::fixtures::{
    ALT, CONTROL, KEY_A, KEY_BACKTAB, KEY_CONTROL, KEY_ESCAPE, KEY_F5, KEY_RETURN, KEY_SHIFT,
    KEY_SPACE, KEY_TAB, KEYPAD, META, OpenWindow, SHIFT,
};
use std::cell::RefCell;
use std::rc::Rc;
use tessera_i18n::{FluentArgs, Localizer};
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::chord::RecordedChord;
use tessera_ui::preferences::edit::{Edit, change_for};
use tessera_ui::preferences::sections::describe_shortcuts;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui::view_model::UiModel;
use tessera_ui_qt::peers::factory::{QtFactory, realize_tree};
use tessera_ui_qt::peers::recorder::recorded;

/// The press of `recorded(key, modifiers)` as a recorded combination, `text` its accelerator.
fn accelerator(key: i32, modifiers: i32, text: &str) {
    assert_eq!(
        recorded(key, modifiers),
        RecordedChord::Chord(text.to_owned())
    );
}

/// The press `recorded(key, modifiers)` refuses to record while the reader may still fix it.
fn needs_modifier(key: i32, modifiers: i32) {
    assert_eq!(recorded(key, modifiers), RecordedChord::NeedsModifier);
}

/// The press `recorded(key, modifiers)` ignores, without telling the reader a thing.
fn ignored(key: i32, modifiers: i32) {
    assert_eq!(recorded(key, modifiers), RecordedChord::Ignore);
}

/// The node of the window that holds the rows of a page.
fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

// The four base combinations of the Shortcuts page: a collapsed group with one row per
// combination, whose value the delegate's four boxes read and write. A tick confirms the whole
// list as the row's text; a list the shared check refuses is never sent.
type Sent = Rc<RefCell<Vec<PreferencesChange>>>;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

/// The Shortcuts page as the core declares it: the state, the tree and the peers that
/// realized it.
struct Page {
    state: Rc<RefCell<tessera_ui::preferences::pages::shortcuts::ShortcutsPageState>>,
    realizer: Realizer<QtFactory>,
    sent: Sent,
}

impl Page {
    /// The page over the session of `session`, so an edit changes the model the page reads.
    fn open(session: &crate::support::fixtures::Session) -> Self {
        let window = session.state();
        let state = Rc::new(RefCell::new(
            tessera_ui::preferences::pages::shortcuts::ShortcutsPageState::new(
                content(),
                window.localizer(),
                Box::new({
                    let window = Rc::clone(&window);
                    move || window.areas_snapshot().0
                }),
            ),
        ));
        let sent = session.sent.clone();
        let events: tessera_ui::toolkit::event::EventSink = {
            let (state, window) = (Rc::clone(&state), Rc::clone(&window));
            Rc::new(move |event| {
                let tessera_ui::toolkit::event::UiEvent::Control { node, input } = event else {
                    return;
                };
                let mut state = state.borrow_mut();
                let effects = state.on_event(&node, input);
                let _ = tessera_ui::preferences::pages::driver::settle(
                    &mut *state,
                    effects,
                    &|change| window.areas_change(change),
                );
            })
        };
        let mut realizer = Realizer::new(QtFactory::new(events));
        realize_tree(
            &mut realizer,
            &DrawnValues::DEFAULT,
            &window.localizer(),
            state.borrow().tree(),
        )
        .expect("the shortcuts page realizes in containers");
        Self {
            state,
            realizer,
            sent,
        }
    }

    /// The node of the tree whose id ends with `suffix`.
    fn node(&self, suffix: &str) -> Option<NodeId> {
        self.state
            .borrow()
            .tree()
            .nodes()
            .find(|node| node.id.to_string().ends_with(suffix))
            .map(|node| node.id.clone())
    }

    /// The text of the node whose id ends with `suffix`, in the page's language.
    fn text(&self, suffix: &str) -> String {
        let localizer = Localizer::with_locale("en");
        self.state
            .borrow()
            .tree()
            .nodes()
            .find(|node| node.id.to_string().ends_with(suffix))
            .and_then(|node| node.text.as_ref())
            .map(|text| text.resolve(&localizer))
            .unwrap_or_default()
    }

    /// The reader ticks (or unticks) the box of the node whose id ends with `suffix`.
    fn tick(&mut self, suffix: &str, on: bool) {
        let Some(node) = self.node(suffix) else {
            return;
        };
        self.realizer.factory().send(&node, Edit::Toggle(on));
        realize_tree(
            &mut self.realizer,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            self.state.borrow().tree(),
        )
        .expect("the shortcuts page realizes in containers");
    }

    /// The reader presses the node whose id ends with `suffix`.
    fn press(&mut self, suffix: &str) {
        let Some(node) = self.node(suffix) else {
            return;
        };
        self.realizer.factory().send(&node, Edit::Press);
        realize_tree(
            &mut self.realizer,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            self.state.borrow().tree(),
        )
        .expect("the shortcuts page realizes in containers");
    }

    /// The reader opens the fold of the base combinations.
    fn open_bases(&mut self) {
        self.press("bases");
    }

    /// The reader asks for every command, not only the main actions.
    fn show_all(&mut self) {
        self.press("filters/chip:all");
    }
}

crate::support::qt_tests! {
    fn a_chord_with_a_command_modifier_is_confirmed_as_its_gtk_name() {
        accelerator(KEY_SPACE, ALT, "<Alt>space");
        accelerator(KEY_A, CONTROL | ALT, "<Control><Alt>a");
        accelerator(KEY_A, SHIFT | CONTROL | META, "<Control><Shift><Super>a");
        accelerator(KEY_F5, SHIFT, "<Shift>F5");
    }

    fn a_key_without_a_modifier_is_no_shortcut() {
        needs_modifier(KEY_A, 0);
        needs_modifier(KEY_SPACE, 0);
        needs_modifier(KEY_RETURN, 0);
        needs_modifier(KEY_F5, 0);
        // The keypad is a flag of the press, not a modifier of the shortcut.
        needs_modifier(KEY_A, KEYPAD);
    }

    fn shift_alone_never_names_a_key_that_writes_text() {
        needs_modifier(KEY_A, SHIFT);
        needs_modifier(KEY_SPACE, SHIFT);
        needs_modifier(KEY_RETURN, SHIFT);
        needs_modifier(KEY_ESCAPE, SHIFT);
        needs_modifier(0x21, SHIFT);
    }

    fn a_modifier_alone_is_never_a_combination() {
        ignored(KEY_SHIFT, SHIFT);
        ignored(KEY_CONTROL, CONTROL);
    }

    fn escape_alone_cancels_and_tab_in_every_form_leaves() {
        assert_eq!(recorded(KEY_ESCAPE, 0), RecordedChord::Cancel);
        assert_eq!(recorded(KEY_TAB, 0), RecordedChord::Leave);
        assert_eq!(recorded(KEY_TAB, CONTROL), RecordedChord::Leave);
        assert_eq!(recorded(KEY_BACKTAB, SHIFT), RecordedChord::Leave);
        // With a command modifier Escape is a combination like any other.
        accelerator(KEY_ESCAPE, CONTROL, "<Control>Escape");
    }

    fn every_recordable_key_is_an_accelerator_the_preferences_accept() {
        let localizer = Localizer::with_locale("en");
        let model = UiModel::for_locale("en").preferences;
        let row = describe_shortcuts(&localizer)
            .into_iter()
            .next()
            .expect("a shortcut row");
        let named = [
            KEY_SPACE,
            KEY_RETURN,
            KEY_ESCAPE,
            0x2c,
            0x2d,
            0x2e,
            0x3d,
            0x5b,
            0x5d,
            0x0100_0003,
            0x0100_0007,
            0x0100_0012,
            0x0100_0013,
            0x0100_0014,
            0x0100_0015,
        ];
        let letters = 0x41..=0x5a;
        let digits = 0x30..=0x39;
        let function_keys = 0x0100_0030..=0x0100_0052;
        for code in named
            .into_iter()
            .chain(letters)
            .chain(digits)
            .chain(function_keys)
        {
            let RecordedChord::Chord(name) = recorded(code, CONTROL) else {
                panic!("{code:#x} with Control is not recorded");
            };
            let accepted = change_for(&row.key, Edit::Text(name.clone()), &model, &localizer);
            assert_eq!(
                accepted,
                Some(Ok(PreferencesChange::SetShortcut {
                    shortcut: row.action,
                    accelerator: name.clone(),
                })),
                "{name} is not accepted"
            );
        }
    }

    fn no_combination_is_captured_outside_recording() {
        use tessera_ui::toolkit::recorder::{CaptureTransition, ShortcutCaptureMachine};
        use tessera_ui_qt::peers::recorder::{QtKeyEvent, capture_qt_key};

        let mut machine = ShortcutCaptureMachine::new();
        assert!(!machine.is_active(), "capture starts idle");
        for pressed in [true, false] {
            assert_eq!(
                capture_qt_key(
                    &mut machine,
                    QtKeyEvent {
                        key_code: KEY_A,
                        modifiers: CONTROL,
                        pressed,
                    },
                ),
                CaptureTransition::Ignored,
                "a press outside recording is no combination",
            );
        }
        assert!(!machine.is_active(), "nothing started the capture");
    }

    fn a_key_outside_the_accepted_set_never_records() {
        // Key_Menu does not name a key the preferences accept.
        ignored(0x0100_0055, CONTROL);
    }

    fn an_exclamation_key_records_the_key_under_it() {
        accelerator(0x21, CONTROL, "<Control>1");
    }

    fn shift_with_digits_and_symbols_unshift_when_combined_with_command_modifiers() {
        accelerator(0x21, CONTROL | SHIFT, "<Control><Shift>1");
        accelerator(0x40, CONTROL | SHIFT, "<Control><Shift>2");
        accelerator(0x23, ALT | SHIFT, "<Alt><Shift>3");
        accelerator(0x24, META | SHIFT, "<Shift><Super>4");
        accelerator(0x25, CONTROL | SHIFT, "<Control><Shift>5");
        accelerator(0x5e, CONTROL | SHIFT, "<Control><Shift>6");
        accelerator(0x26, CONTROL | SHIFT, "<Control><Shift>7");
        accelerator(0x2a, CONTROL | SHIFT, "<Control><Shift>8");
        accelerator(0x28, CONTROL | SHIFT, "<Control><Shift>9");
        accelerator(0x29, CONTROL | SHIFT, "<Control><Shift>0");
    }

    /// The base combinations are a fold of the Shortcuts page: the chip that opens them, the
    /// hint that introduces them and the four combinations, each with the boxes that tick its
    /// modifiers.
    fn the_bases_group_has_four_combinations_with_four_boxes_each() {
        let session = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                model.shortcuts.modifier_groups = [
                    Some(names(&["option", "shift"])),
                    Some(names(&["option", "shift", "control"])),
                    None,
                    Some(names(&["command"])),
                ];
            })
            .session();
        let mut page = Page::open(&session);
        page.open_bases();
        // The hint introduces the group under its heading, as the GTK page does: its row holds
        // the note that carries the text.
        assert_eq!(
            page.text("bases/hint/text"),
            Localizer::with_locale("en").text("ui-shortcuts-bases-hint")
        );
        // The four combinations, each with the keys the reader ticks.
        for (number, _keys) in [
            (1, vec!["option", "shift"]),
            (2, vec!["option", "shift", "control"]),
            (3, vec![]),
            (4, vec!["command"]),
        ] {
            let group = format!("bases/group:{number}");
            assert_eq!(
                page.text(&group),
                format!("Base combination {number}")
            );
            let state = page.state.borrow();
            let tree = state.tree();
            let keys: Vec<_> = tree
                .nodes()
                .filter(|node| node.id.to_string().contains(&format!("{group}/keys/key:")))
                .collect();
            assert_eq!(keys.len(), 4, "{group} has four boxes");
        }
    }

    /// Ticking a box sends the whole group, as the GTK page does.
    fn ticking_a_box_sends_the_whole_group() {
        let session = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                model.shortcuts.modifier_groups[0] = Some(names(&["option", "shift"]));
            })
            .session();
        let mut page = Page::open(&session);
        page.open_bases();
        // What ticking the `command` box confirms.
        page.tick("bases/group:1/keys/key:command", true);
        assert_eq!(
            *page.sent.borrow(),
            [PreferencesChange::SetModifierGroup {
                group: 1,
                modifiers: names(&["option", "shift", "command"]),
            }]
        );
    }

    /// An invalid group is refused before it is sent: the box is ticked again.
    fn an_invalid_group_is_refused_before_it_is_sent() {
        let session = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                model.shortcuts.modifier_groups[0] = Some(names(&["option"]));
            })
            .session();
        let mut page = Page::open(&session);
        page.open_bases();
        // What unticking its one box confirms.
        page.tick("bases/group:1/keys/key:option", false);
        assert!(
            page.sent.borrow().is_empty(),
            "nothing is sent: {:?}",
            page.sent.borrow()
        );
        let mut args = FluentArgs::new();
        args.set("number", 1);
        assert_eq!(
            page.text("bases/group:1/refusal"),
            Localizer::with_locale("en").text_with("error-ui-modifier-group-empty", &args)
        );
    }

    /// Root cause of the same GTK sentence on every Qt shortcut row: the shared factory worded
    /// each row with `ui-shortcuts-hint` ("Use GTK key combinations such as <Control><Alt>Return")
    /// as its description; the Qt row records a key press and never types an accelerator. The
    /// page has one row for every command, none with a description, and no sentence of it
    /// speaks of GTK.
    fn the_shortcut_rows_do_not_speak_of_gtk() {
        let session = OpenWindow::builder().locale("en").session();
        let mut page = Page::open(&session);
        page.show_all();
        let localizer = Localizer::with_locale("en");
        let state = page.state.borrow();
        let mut rows = 0;
        for node in state.tree().nodes() {
            if let Some(text) = &node.text {
                let text = text.resolve(&localizer);
                assert!(!text.contains("GTK"), "{}: {text:?} speaks of GTK", node.id);
            }
            if node.kind == NodeKind::ListRow && node.id.key("row").is_some() {
                rows += 1;
                assert!(
                    node.children
                        .iter()
                        .all(|child| child.id != node.id.child("description")),
                    "{} repeats a hint",
                    node.id
                );
            }
        }
        let commands = tessera_ui::preferences::sections::describe_command_shortcuts(
            &localizer,
            &session.state().areas_snapshot().0,
        );
        assert_eq!(rows, commands.len(), "one row per command");
        // The line that says the shortcuts are not registered, and no introduction.
        assert!(state.tree().nodes().any(|node| {
            node.kind == NodeKind::Note
                && node.text.as_ref().map(|text| text.resolve(&localizer))
                    == Some(localizer.text("ui-shortcuts-not-registered"))
        }));
    }

    /// Each combination says how many shortcuts use it.
    fn each_combination_says_how_many_shortcuts_use_it() {
        let session = OpenWindow::builder()
            .locale("en")
            .edit(|model| {
                model.shortcuts.modifier_groups[2] = None;
                model.shortcuts.modifier_groups[3] = Some(names(&["command"]));
                model.shortcuts.modifier_group_uses = [23, 25, 0, 3];
            })
            .session();
        let mut page = Page::open(&session);
        page.open_bases();
        let localizer = Localizer::with_locale("en");
        let uses = |count: usize| {
            let mut args = FluentArgs::new();
            args.set("count", count);
            localizer.text_with("ui-shortcuts-base-uses", &args)
        };
        assert_eq!(page.text("bases/group:1/description"), uses(23));
        assert_eq!(page.text("bases/group:2/description"), uses(25));
        assert_eq!(
            page.text("bases/group:3/description"),
            localizer.text("ui-shortcuts-base-unset")
        );
        assert_eq!(page.text("bases/group:4/description"), uses(3));
    }
}
