// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn saved_shortcut_describes_the_action_after_a_prompt_update() {
    use tessera_ui::toolkit::component::{NodeKind, TextRef, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::Position;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Align, Axis, ContainerHint};
    use tessera_ui_linux_test_support::gtk::accessible::accessible_property_text;
    if !crate::preferences::display_available(
        "saved_shortcut_describes_the_action_after_a_prompt_update",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("gtk4::init");
        let heard = |button: &gtk4::Button| {
            accessible_property_text(button, gtk4::AccessibleProperty::Description)
        };
        let (button, recording) =
            GtkRecorder::button(Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}));
        let node = |text: Option<tessera_i18n::Message>, action: bool, keys: Option<&str>| {
            let mut tree = TreeNode::new(
                NodeId::root(Surface::Preferences),
                NodeKind::ShortcutRecorder,
            );
            if let Some(text) = text {
                tree = tree.with_text(TextRef::new(text));
            }
            if action {
                tree = tree.with_shortcut_action(TextRef::verbatim("Change"));
            }
            if let Some(keys) = keys {
                tree = tree
                    .with_subject(TextRef::verbatim("Pause"))
                    .with_state(NodeState::Text(keys.into()));
            }
            ResolvedNode::of(
                &tree,
                None,
                0,
                Position::Container(ContainerHint {
                    axis: Axis::Vertical,
                    align: Align::Start,
                    gap: None,
                    pad: None,
                    drawn_gap: None,
                    min_height: None,
                    max_children_per_line: None,
                    wrap: false,
                    line_gap: None,
                    shares: true,
                    columns: None,
                    trail: false,
                    buttons: None,
                    grid: None,
                    title_gap: None,
                    flush: false,
                    pad_name: None,
                }),
                &recording.localizer,
                Rc::new(DrawnValues::DEFAULT),
            )
        };
        recording.take(&node(
            Some(tessera_i18n::ids::UI_SHORTCUTS_RECORDING_PROMPT),
            false,
            None,
        ));
        assert!(!recording.prompt.borrow().is_empty());
        recording.take(&node(None, false, None));
        assert_eq!(*recording.prompt.borrow(), "");
        recording.take(&node(None, true, Some("<Control>F9")));
        recording.show();
        assert_eq!(recording.combination_text(), "Ctrl+F9");
        assert_eq!(
            heard(&button).as_deref(),
            Some("Pause, shortcut Ctrl+F9"),
            "a reader hears the command with its keys"
        );
        assert_eq!(button.label().as_deref(), Some("Change"));
        assert!(!button.has_css_class("flat"));
        button.emit_clicked();
        assert_eq!(
            button.label().as_deref(),
            Some(recording.prompt.borrow().as_str())
        );
        recording.take(&node(None, false, Some("")));
        recording.show();
        assert_eq!(
            heard(&button).as_deref(),
            Some("Pause, shortcut Disabled"),
            "a reader hears that the command has no keys"
        );
    });
}

#[test]
fn a_second_start_while_recording_keeps_one_inhibit_request() {
    let mut listening = Listening::Idle;
    assert!(listening.start(), "the first start begins the recording");
    listening.requested(false);
    let waiting = listening;

    assert!(!listening.start(), "a second start asks for nothing");
    assert_eq!(listening, waiting, "and keeps the request it waits on");

    assert!(listening.stop());
    assert_eq!(
        listening,
        Listening::Idle,
        "a stop leaves no pending request"
    );
}

#[test]
fn the_focus_loss_of_a_pending_request_does_not_end_the_recording() {
    let mut listening = Listening::Idle;
    listening.start();
    listening.requested(false);
    assert!(
        !listening.focus_loss_ends(),
        "the permission dialog took it"
    );

    listening.focus_gained();
    assert!(
        listening.focus_loss_ends(),
        "a later loss is the reader leaving"
    );
}

/// The edits a recorder sent, in order, and the recorder that sent them.
fn recorder_with_log() -> (gtk4::Button, Rc<Recording>, Rc<RefCell<Vec<Edit>>>) {
    assert!(
        crate::preferences::display_available("recorder"),
        "the recorder tests need a display: run them through the x11 live session"
    );
    gtk4::init().expect("gtk4::init");
    let sent = Rc::new(RefCell::new(Vec::new()));
    let (button, recording) = GtkRecorder::button(Rc::new(Localizer::with_locale("en")), {
        let sent = Rc::clone(&sent);
        Rc::new(move |edit| sent.borrow_mut().push(edit))
    });
    (button, recording, sent)
}

/// The page learns that a recorder listens and that it left: Escape is answered from that.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_recorder_tells_the_core_when_it_starts_and_when_it_leaves() {
    gtk4::test_synced(|| {
        let (button, recording, sent) = recorder_with_log();
        button.emit_clicked();
        assert_eq!(*sent.borrow(), [Edit::Toggle(true)]);

        recording.key_pressed(Key::Tab, 0, gtk4::gdk::ModifierType::empty());
        assert_eq!(*sent.borrow(), [Edit::Toggle(true), Edit::Toggle(false)]);
    });
}

/// Escape alone is the page's question: the recorder stops listening, sends nothing and lets
/// the key go on, so the core answers it from the recording it was told about.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_on_a_recorder_is_left_to_the_core() {
    gtk4::test_synced(|| {
        let (button, recording, sent) = recorder_with_log();
        button.emit_clicked();

        let answer = recording.key_pressed(Key::Escape, 0, gtk4::gdk::ModifierType::empty());

        assert_eq!(answer, glib::Propagation::Proceed);
        assert!(!recording.listening.get().is_recording());
        assert_eq!(*sent.borrow(), [Edit::Toggle(true)], "Escape sends nothing");
    });
}

#[test]
fn a_granted_request_ends_on_the_first_focus_loss() {
    let mut listening = Listening::Idle;
    listening.start();
    listening.requested(true);
    assert!(listening.focus_loss_ends());
}

#[test]
fn an_idle_recorder_ignores_the_inhibit_answer() {
    let mut listening = Listening::Idle;
    listening.requested(false);
    listening.focus_gained();
    assert_eq!(listening, Listening::Idle);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn idle_recorder_renders_each_key_as_a_keycap_pill() {
    gtk4::test_synced(|| {
        let (button, recording, _sent) = recorder_with_log();
        recording
            .accelerator
            .replace("<Alt><Shift>space".to_owned());
        recording.prompt.replace("Press a key…".to_owned());
        recording.show();

        assert!(button.has_css_class("flat"));
        let row = button
            .child()
            .and_downcast::<gtk4::Box>()
            .expect("idle combination renders a box of keycaps");
        assert_eq!(row.orientation(), gtk4::Orientation::Horizontal);
        let mut caps = Vec::new();
        let mut seps = 0;
        let mut child = row.first_child();
        while let Some(widget) = child {
            let label = widget
                .downcast_ref::<gtk4::Label>()
                .expect("each keycap is a label");
            if label.has_css_class("keycap") {
                caps.push(label.text().to_string());
            } else {
                assert_eq!(label.text(), "+");
                seps += 1;
            }
            child = widget.next_sibling();
        }
        assert_eq!(caps, ["Alt", "Shift", "Space"]);
        assert_eq!(seps, 2);

        button.emit_clicked();
        assert!(!button.has_css_class("flat"));
        assert!(button.has_css_class(RECORDING_CLASS));
        assert_eq!(button.label().as_deref(), Some("Press a key…"));
    });
}
