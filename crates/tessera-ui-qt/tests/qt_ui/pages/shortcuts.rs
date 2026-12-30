// SPDX-License-Identifier: GPL-3.0-or-later
//! The recorder of a shortcut row tells the page when it starts and stops listening
//! (`Edit::Toggle` on its node); Escape is then the page's to answer, never the control's. KDE's
//! recorder listens for as long as the page says that the row records, and no longer.

use crate::support;
use crate::support::fixtures::{ALT, CONTROL, KEY_ESCAPE, KEY_U, OpenWindow, Probe, Shortcut};
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::sections::{ShortcutFilter, describe_shortcuts};
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui_qt::platform::shim::{self, Politeness};

fn focus_main(refuse: Option<&'static str>) -> Shortcut {
    let open = OpenWindow::builder()
        .refuse(refuse)
        .edit(|model| {
            model
                .shortcuts
                .command_accelerators
                .insert("focus-main".into(), "<Alt>j".into());
        })
        .follow(|model, change| {
            let accelerator = match change {
                PreferencesChange::SetShortcut { accelerator, .. }
                | PreferencesChange::SetCommandShortcut { accelerator, .. } => accelerator,
                _ => return,
            };
            model
                .shortcuts
                .command_accelerators
                .insert("focus-main".into(), accelerator.clone());
        })
        .open();
    open.show(SectionId::Shortcuts);
    open.choose_filter(ShortcutFilter::All);
    let row = Shortcut {
        open,
        key: "focus-main".into(),
    };
    assert!(support::until(|| row
        .open
        .root
        .text_of(&row.part("title"), "text")
        .is_some()));
    row
}

fn record_and_listen(row: &Shortcut) -> Vec<(Politeness, String)> {
    shim::record_announcements(true);
    row.record(KEY_U, CONTROL | ALT);
    let heard = shim::take_announcements();
    shim::record_announcements(false);
    heard
}

/// Starts the recorder of the row of `command`, as Change does.
fn start(row: &Shortcut, command: &str) -> String {
    let recorder = format!("shortcuts-recorder-{command}");
    row.open.click(
        &format!("shortcuts-alter-{command}"),
        "the row can be changed",
    );
    assert!(
        support::until(|| row.open.text(&recorder, "recording") == "true"),
        "{command} never started recording"
    );
    support::settle();
    recorder
}

/// Presses Ctrl+Alt+K in the window.
fn press_a_combination(row: &Shortcut) {
    row.open.root.press_key("", 0x4b, 0x0c00_0000, "k");
    support::settle();
}

crate::support::qt_tests! {
    fn change_button_focus_is_a_mark_on_its_card() {
        use crate::support::fixtures::{PinnedAccent, PinnedScheme};
        use tessera_ui::accent::parse_hex_rgb;
        use tessera_ui_qt::platform::bridge::{Announcement, announce};
        let _scheme = PinnedScheme::new(false);
        let _accent = PinnedAccent::new((0x35, 0x84, 0xe4));
        let row = focus_main(None);
        let root = row.open.root;
        let button = format!("shortcuts-alter-{}", row.key);
        let recorder = format!("shortcuts-recorder-{}", row.key);
        assert!(root.emit(&recorder, "forceActiveFocus"));
        assert!(support::until(|| row.open.text(&button, "visualFocus") == "true"));
        let raw = [255; 3];
        announce(Announcement::FreeAccent(Some(raw)));
        support::settle();
        let ground = parse_hex_rgb(&row.open.text(&format!("shortcuts-recfield-{}", row.key), "ground")).expect("card ground");
        let mark = tessera_ui::accent::AccentPaint::new(raw, false, ground).mark();
        assert_eq!(root.items_painting(&button, mark), Some(1), "the focused Change button does not paint the contrast mark {mark:?}");
        announce(Announcement::FreeAccent(None));
    }

    fn recording_keeps_legible_text_and_a_distinct_focus_edge() {
        use crate::support::fixtures::{PinnedAccent, PinnedScheme};
        use tessera_ui::accent::parse_hex_rgb;
        use tessera_ui::wcag::contrast_ratio;
        use tessera_ui_qt::platform::bridge::{Announcement, announce};

        let _scheme = PinnedScheme::new(false);
        let _accent = PinnedAccent::new((0x35, 0x84, 0xe4));
        let row = focus_main(None);
        start(&row, &row.key);
        let parse = |rgba: String| parse_hex_rgb(&rgba).expect("opaque RGB");
        let field = format!("shortcuts-recfield-{}", row.key);
        let prompt = format!("shortcuts-recprompt-{}", row.key);
        let native_edge = row.open.text(&field, "edge");
        let native_ink = row.open.text(&prompt, "color");
        assert_eq!(native_edge, tessera_ui::accent::to_hex([0x35, 0x84, 0xe4]));
        announce(Announcement::FreeAccent(Some([0x35, 0x84, 0xe4])));
        support::settle();
        let fill = parse(row.open.text(&field, "ground"));
        let edge = parse(row.open.text(&field, "edge"));
        let ink = parse(row.open.text(&prompt, "color"));
        let root = row.open.root;
        assert_eq!(root.items_painting(&prompt, ink), Some(1), "the prompt does not paint its ink");
        assert_eq!(root.items_painting(&field, edge), Some(1), "the recorder does not paint its focus edge");
        assert_eq!(root.items_painting(&field, fill), Some(1), "the recorder does not paint its ground");
        let contrast = |foreground: [u8; 3]| contrast_ratio(foreground.map(f64::from), fill.map(f64::from));
        let (text, focus) = (contrast(ink), contrast(edge));
        println!("recorder paint: prompt {text:.3}:1, focus {focus:.3}:1");
        assert!(text >= 4.5, "recording prompt fades against its ground");
        assert!(focus >= 3.0, "focus edge fades against its ground");
        assert_ne!(ink, edge, "the focus edge has inherited the prompt ink");
        announce(Announcement::FreeAccent(None));
        support::settle();
        assert_eq!(row.open.text(&field, "edge"), native_edge);
        assert_eq!(row.open.text(&prompt, "color"), native_ink);
    }

    fn recorded_shortcut_speaks_the_action_and_keys_once() {
        let row = focus_main(None);
        let action = row.text("title", "text");
        let heard = record_and_listen(&row);
        let result = row.open.text("shortcuts-announcement", "text");
        assert!(!action.is_empty() && result.contains(&action), "{result}");
        assert!(result.contains("Ctrl+Alt+U"), "{result}");
        let shortcuts: Vec<_> = heard.into_iter()
            .filter(|(_, text)| text.contains(&action) || text.contains("Ctrl+Alt+U"))
            .collect();
        assert_eq!(shortcuts, vec![(Politeness::Polite, result)]);
    }

    fn recorded_shortcut_updates_the_change_button_description() {
        let row = focus_main(None);
        let description = || row.open.root.accessible_description(&row.part("shortcuts-alter"));
        assert_eq!(description().as_deref(), Some("Alt+J"));
        row.record(KEY_U, CONTROL | ALT);
        assert_eq!(description().as_deref(), Some("Ctrl+Alt+U"));
    }

    fn recorded_shortcut_refusal_keeps_the_previous_keys() {
        let row = focus_main(Some("taken"));
        let heard = record_and_listen(&row);
        assert!(row.open.text("feedback", "text").contains("taken"));
        assert!(heard.iter().all(|(_, text)| !text.contains("Ctrl+Alt+U")), "{heard:?}");
        let description = row.open.root.accessible_description(&row.part("shortcuts-alter"));
        assert_eq!(description.as_deref(), Some("Alt+J"));
    }

    /// Escape while a recorder listens stops it and keeps the window; the next Escape, with
    /// nothing left to drop, closes the window.
    fn escape_while_a_recorder_listens_is_answered_by_the_page() {
        let row = Shortcut::new(None);
        let recorder = row.part("recorder");
        assert!(row.open.root.emit(&recorder, "startCapturing"));
        support::settle();
        assert!(row.open.root.press_key("", KEY_ESCAPE, 0, ""));
        support::settle();
        assert_eq!(row.open.text("preferences", "visible"), "true", "the first Escape closed the window");
        assert!(row.open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| row.open.text("preferences", "visible") == "false"),
            "the Escape after the recording did not close the window"
        );
    }

    /// After Cancel no key can replace the shortcut: KDE's recorder stops with the row.
    fn cancel_stops_the_recorder_and_keeps_the_shortcut() {
        let row = Shortcut::new(None);
        let held = row.text("recorder", "keySequence");
        let recorder = start(&row, &row.key);
        row.open.click(&format!("shortcuts-cancel-{}", row.key), "a recording can be cancelled");
        support::settle();
        assert_eq!(row.open.text(&recorder, "recording"), "false", "KDE still records");
        press_a_combination(&row);
        assert!(row.open.sent().is_empty(), "a cancelled recording sent {:?}", row.open.sent());
        assert_eq!(row.text("recorder", "keySequence"), held);
    }

    /// The core marks the row that records: the row shows it and KDE's recorder listens, with
    /// no press on the row.
    fn the_row_the_core_marks_as_recording_shows_it_and_listens() {
        let row = focus_main(None);
        let app = row.open.app();
        let node = app
            .controller()
            .page()
            .expect("the Shortcuts page is open")
            .tree()
            .nodes()
            .find(|node| {
                node.kind == NodeKind::ShortcutRecorder
                    && node.id.to_string().contains(&format!("row:{}/", row.key))
            })
            .expect("the row has a recorder")
            .id
            .clone();
        app.post(WindowInput::Edit(node, Edit::Toggle(true)));
        let recorder = row.part("recorder");
        assert!(
            support::until(|| row.open.text(&recorder, "recording") == "true"),
            "the row does not show the recording the core started"
        );
        assert_eq!(row.open.text(&format!("shortcuts-recfield-{}", row.key), "visible"), "true");
        press_a_combination(&row);
        assert_eq!(row.open.sent().len(), 1, "KDE's recorder does not listen");
        assert_eq!(row.open.text(&recorder, "recording"), "false");
    }

    /// One row records at a time: Change on another row ends the first recording.
    fn a_second_recording_stops_the_first() {
        let row = Shortcut::new(None);
        let described = describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"));
        let second = described
            .iter()
            .map(|shortcut| shortcut.key.strip_prefix("shortcuts.").unwrap_or(&shortcut.key))
            .find(|key| *key != row.key)
            .expect("a second command");
        let first = start(&row, &row.key);
        let next = start(&row, second);
        assert_eq!(row.open.text(&first, "recording"), "false", "both rows record");
        assert_eq!(row.open.text(&next, "recording"), "true", "the second row stopped too");
        press_a_combination(&row);
        let sent = row.open.sent();
        assert_eq!(sent.len(), 1, "one row takes the keys: {sent:?}");
        assert_eq!(row.open.text(&next, "recording"), "false");
    }
}
