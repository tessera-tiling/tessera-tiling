// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor as the rules page uses it: it grows with the parts it adds, shares a row between the small-windows field and switch, offers an edit button for a rule written by hand, and keeps the focus and the toasts of cancelling, removing and undoing a rule.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! They are made transparent and click-through before the run loop can draw them and closed
//! at the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_rule_editor_sheet_support.rs");
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
    use objc2_foundation::NSString;

    /// A part the editor adds while it is open (the title field of "Title contains") grows the
    /// sheet up to the window it hangs from; what is taller scrolls, so Cancel and Save are
    /// always reached.
    fn the_rules_editor_grows_with_what_it_adds(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            rules_model(),
            Rc::new(rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let sheet = open_editor(&adapter, mtm);
        let content = sheet.contentView().expect("the editor has content");
        let before = content.frame().size.height;
        let contains = localizer.text("ui-rule-editor-match-contains");
        let radio = labelled(&content, &contains)
            .unwrap_or_else(|| panic!("the editor offers no \"{contains}\""));
        // SAFETY: a radio of the editor, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { radio.performClick(None) });
        spin_pooled();
        let content = sheet.contentView().expect("the editor has content");
        let room = sheet.contentLayoutRect().size.height;
        assert!(
            content.frame().size.height <= room + 0.5,
            "the editor content is {} tall in a sheet of {room} (it was {before}): its foot is \
             out of reach",
            content.frame().size.height,
        );
        for id in ["ui-rule-editor-cancel", "ui-rule-editor-save"] {
            let name = localizer.text(id);
            let button = find(&content, &|view| {
                view.downcast_ref::<NSButton>()
                    .is_some_and(|button| button.title().to_string() == name)
            })
            .unwrap_or_else(|| panic!("the editor offers no \"{name}\""));
            // Taller than the sheet's room, the editor scrolls; the button is reached.
            button.scrollRectToVisible(button.bounds());
            content.layoutSubtreeIfNeeded();
            let whole = button.convertRect_toView(button.bounds(), None);
            let view = button.enclosingScrollView().map_or_else(
                || content.clone(),
                |scroll| scroll.contentView().into_super(),
            );
            let room = view.convertRect_toView(view.bounds(), None);
            assert!(
                whole.origin.y >= room.origin.y - 0.5
                    && whole.origin.y + whole.size.height <= room.origin.y + room.size.height + 0.5,
                "\"{name}\" {whole:?} is out of what the sheet shows {room:?}"
            );
        }
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// The small windows row holds the field of the size, its unit and the switch on one line,
    /// in the order of the tree (pages/rules.rs, `small_windows`).
    fn the_small_windows_field_and_switch_share_a_row(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            rules_model(),
            Rc::new(rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let name = localizer.text("ui-label-float-small-windows");
        let content = window.contentView().expect("the window has content");
        let switch = find(&content, &|view| {
            view.downcast_ref::<NSSwitch>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == name)
        })
        .unwrap_or_else(|| panic!("the Rules page has no \"{name}\" switch"));
        // The switch stands in a line with its caption; the line is in the row.
        // SAFETY: plain getters of views of the window, on the main thread.
        let row = unsafe {
            let line = switch.superview().expect("the switch is in a line");
            line.superview().expect("the switch is in a row")
        };
        let field = find(&row, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.isEditable())
        })
        .expect("the field of the size is in the row of the switch");
        let in_row = |view: &NSView| row.convertRect_fromView(view.bounds(), Some(view));
        content.layoutSubtreeIfNeeded();
        let (switch_frame, field_frame) = (in_row(&switch), in_row(&field));
        assert!(
            field_frame.origin.y < switch_frame.origin.y + switch_frame.size.height
                && field_frame.origin.y + field_frame.size.height > switch_frame.origin.y,
            "the field sits on the same line as the switch"
        );
        assert!(
            field_frame.origin.x + field_frame.size.width <= switch_frame.origin.x,
            "the field comes before the switch"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// A rule written by hand has an Edit button like any other. The editor of such a rule
    /// keeps its expression:
    /// `rules_state_editor_of_a_rule_written_by_hand_keeps_its_expression` (rules/editor.rs).
    fn a_rule_written_by_hand_offers_an_edit_button(mtm: MainThreadMarker) {
        let model = || {
            let mut model = rules_model();
            model.floating.applications[0].window_titles = vec!["^Doc.*s$".to_owned()];
            model
        };
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let edit = localizer.text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let content = window.contentView().expect("the window has content");
        assert!(
            labelled(&content, &edit).is_some(),
            "the rule row offers no \"{edit}\" for a rule written by hand"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// Cancel closes the editor and gives the focus back to the control that opened it, the
    /// Edit button of the rule, and says nothing.
    fn cancel_returns_the_focus_to_the_opener_in_silence(mtm: MainThreadMarker) {
        let adapter = adapter();
        let localizer = Localizer::with_locale("en");
        let sheet = open_editor(&adapter, mtm);
        let window = shown(mtm)
            .into_iter()
            .find(|window| window.attachedSheet().is_some())
            .expect("the Preferences window holds the sheet");
        let cancel = labelled(
            &sheet.contentView().expect("the editor has content"),
            &localizer.text("ui-rule-editor-cancel"),
        )
        .expect("the editor offers Cancel");
        crate::common::take_posted();
        // SAFETY: a button of the editor, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { cancel.performClick(None) });
        spin_pooled();
        let edit = localizer.text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let opener = labelled(&window.contentView().expect("content"), &edit)
            .expect("the rule row still offers Edit");
        let focused = window.firstResponder().is_some_and(|focus| {
            std::ptr::eq(
                &*focus as *const _ as *const u8,
                &*opener as *const _ as *const u8,
            )
        });
        assert!(
            focused,
            "the focus is not on the Edit button that opened the editor"
        );
        assert!(
            crate::common::take_posted().is_empty(),
            "Cancel says something"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// Removing a rule says so.
    fn removing_a_rule_says_so(mtm: MainThreadMarker) {
        let adapter = adapter();
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let remove = localizer.text_with_pairs(
            "ui-rules-remove-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let button = labelled(&window.contentView().expect("content"), &remove)
            .unwrap_or_else(|| panic!("the rule row offers no \"{remove}\""));
        crate::common::take_posted();
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin_pooled();
        let said = crate::common::take_posted();
        assert!(
            said.contains(&localizer.text("ui-rules-removed")),
            "removing a rule says nothing: {said:?}"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// The focus never lands on "Remove" of the rule that takes the place: a second press would
    /// remove that rule too.
    fn a_removed_rule_never_hands_the_focus_to_the_next_remove(mtm: MainThreadMarker) {
        let apps = ["com.example.alpha", "com.example.beta", "com.example.gamma"];
        let mut model = rules_model();
        let rule = model.floating.applications[0].clone();
        model.floating.applications = apps
            .map(|app| tessera_settings::FloatingBundle {
                bundle_id: app.to_owned(),
                ..rule.clone()
            })
            .into();
        let held = Rc::new(std::cell::RefCell::new(model.clone()));
        let (read, write) = (Rc::clone(&held), Rc::clone(&held));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model,
            Rc::new(move || read.borrow().clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                tessera_ui::preferences::capture::keep(&mut write.borrow_mut(), &change);
                Ok(())
            }),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let content = window.contentView().expect("content");
        let removes = apps.map(|app| {
            localizer.text_with_pairs("ui-rules-remove-for", &[("app", app.to_owned())])
        });
        // The first rule, the last one, then the only one that is left.
        for at in [0, 2, 1] {
            let button = labelled(&content, &removes[at]).expect("the rule offers Remove");
            assert!(
                window.makeFirstResponder(Some(&button)),
                "Remove takes the focus"
            );
            // SAFETY: a button of the page, on the main thread; its action is the page's own.
            autoreleasepool(|_| unsafe { button.performClick(None) });
            spin_pooled();
            assert!(
                labelled(&content, &removes[at]).is_none(),
                "the rule leaves the list"
            );
            let holder = focused_label(&window);
            assert!(
                !removes.contains(&holder),
                "after {:?} the focus is on {holder:?}",
                removes[at]
            );
        }
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn removed_rule_toast_expires(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            rules_model(),
            Rc::new(rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let content = window.contentView().expect("content");
        let remove = localizer.text_with_pairs(
            "ui-rules-remove-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let button = labelled(&content, &remove).expect("remove button");
        autoreleasepool(|_| {
            // SAFETY: a button of the page, on the main thread; its action is the page's own.
            unsafe { button.performClick(None) }
        });
        spin_pooled();
        let undo = localizer.text("ui-rules-undo");
        assert!(titled(&content, &undo).is_some());
        crate::common::spin_for(
            tessera_ui::preferences::pages::notices::TOAST_ACTION_LIFETIME.as_secs_f64() + 0.5,
        );
        assert!(
            titled(&content, &undo).is_none(),
            "undo toast did not expire"
        );
        window.close();
    }

    /// Undo of a removal puts the focus on the pencil of the rule it brought back, and the
    /// pencil is the Edit button the window itself holds as first responder.
    fn undo_puts_the_focus_on_the_pencil_of_the_restored_rule(mtm: MainThreadMarker) {
        let window = remove_then_undo(mtm, rules_model);
        let edit = Localizer::with_locale("en").text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.rule".to_owned())],
        );
        let pencil = labelled(&window.contentView().expect("content"), &edit)
            .expect("the restored rule offers Edit");
        assert_eq!(
            focused_label(&window),
            edit,
            "after Undo the focus is not on the pencil of the restored rule"
        );
        let held = window.firstResponder().expect("a focus");
        assert!(
            std::ptr::eq(
                &*held as *const _ as *const u8,
                &*pencil as *const _ as *const u8
            ),
            "the control with the focus is not the pencil of the restored row"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// After Undo the focus of a rule written by hand stays inside its row, on its pencil.
    fn undo_of_a_rule_written_by_hand_keeps_the_focus_in_its_row(mtm: MainThreadMarker) {
        fn by_hand() -> PreferencesModel {
            let mut model = rules_model();
            model.floating.applications[0].window_titles = vec!["^Doc.*s$".to_owned()];
            model
        }
        let window = remove_then_undo(mtm, by_hand);
        let localizer = Localizer::with_locale("en");
        let content = window.contentView().expect("content");
        let app = [("app", "com.example.rule".to_owned())];
        assert!(
            labelled(
                &content,
                &localizer.text_with_pairs("ui-rules-edit-for", &app)
            )
            .is_some(),
            "a rule written by hand offers no pencil"
        );
        let remove = labelled(
            &content,
            &localizer.text_with_pairs("ui-rules-remove-for", &app),
        )
        .expect("the restored rule is back");
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let row = unsafe { remove.superview() }.expect("the buttons of a rule stand in its row");
        let held = window.firstResponder().expect("the window holds a focus");
        let inside = held
            .downcast_ref::<NSView>()
            .is_some_and(|view| view.isDescendantOf(&row));
        assert!(inside, "after Undo the focus left the restored row");
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// Two rules that open their windows on a workspace.
    fn area_rules_model() -> PreferencesModel {
        let mut model = rules_model();
        model.workspace_assignment_rows = ["com.example.first", "com.example.second"]
            .iter()
            .zip(0u32..)
            .map(
                |(id, workspace)| tessera_ui::preferences::WorkspaceAssignmentRow {
                    id: (*id).to_owned(),
                    window_titles: Vec::new(),
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(workspace),
                    ),
                    enabled: true,
                },
            )
            .collect();
        model
    }

    /// Sends the window the key `code`, as the application does.
    fn send_key(window: &NSWindow, code: u16, flags: NSEventModifierFlags) {
        let text = NSString::new();
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            objc2_core_foundation::CGPoint::ZERO,
            flags,
            0.0,
            window.windowNumber(),
            None,
            &text,
            &text,
            false,
            code,
        )
        .expect("a key event");
        window.sendEvent(&event);
        spin_pooled();
    }

    /// Option and an arrow move the rule whose button holds the focus, and only that: with no
    /// Option, or with the focus outside the list, the arrow moves nothing.
    fn option_and_an_arrow_move_the_rule_that_holds_the_focus(mtm: MainThreadMarker) {
        let submitted = Rc::new(std::cell::RefCell::new(Vec::new()));
        let sink = Rc::clone(&submitted);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            area_rules_model(),
            Rc::new(area_rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let content = window.contentView().expect("content");
        let focus = |app: &str| {
            let sentence =
                localizer.text_with_pairs("ui-rules-edit-for", &[("app", app.to_owned())]);
            let button = labelled(&content, &sentence).expect("the rule offers Edit");
            assert!(window.makeFirstResponder(Some(&button)));
        };
        // 125 is the down arrow; an arrow carries the function flag as the keyboard sends it.
        let arrow = NSEventModifierFlags::Function;
        let option = NSEventModifierFlags::Option | arrow;

        focus("com.example.rule");
        send_key(&window, 125, option);
        focus("com.example.first");
        send_key(&window, 125, arrow);
        assert!(submitted.borrow().is_empty(), "{submitted:?}");

        send_key(&window, 125, option);
        assert_eq!(
            submitted.borrow().as_slice(),
            [PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }]
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// The list of the rules chooses a monitor on macOS, and VoiceOver hears it so after a move.
    fn a_moved_monitor_rule_is_announced_as_one(mtm: MainThreadMarker) {
        let mut model = area_rules_model();
        model.general.workspace_assignments_unsupported = Some("no workspaces".to_owned());
        for (row, key) in model
            .workspace_assignment_rows
            .iter_mut()
            .zip(["one", "two"])
        {
            let monitor = tessera_core::rules::StableMonitor::new(key, format!("Display {key}"));
            row.destination = tessera_core::rules::RuleDestination::current_on(
                monitor.expect("a monitor has a key and a name"),
            );
        }
        let saved = Rc::new(std::cell::RefCell::new(model.clone()));
        let (shown_model, moved) = (Rc::clone(&saved), saved);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model,
            Rc::new(move || shown_model.borrow().clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                tessera_ui_test_support::conformance::rapid_moves::advance(
                    &mut moved.borrow_mut(),
                    &change,
                );
                Ok(())
            }),
        );
        let window = present(&adapter, mtm, SectionId::Rules);
        let content = window.contentView().expect("content");
        let sentence = Localizer::with_locale("en").text_with_pairs(
            "ui-rules-edit-for",
            &[("app", "com.example.first".to_owned())],
        );
        let button = labelled(&content, &sentence).expect("the rule offers Edit");
        assert!(window.makeFirstResponder(Some(&button)));
        crate::common::take_posted();

        let option = NSEventModifierFlags::Option | NSEventModifierFlags::Function;
        send_key(&window, 125, option);
        spin_pooled();

        let posted = crate::common::take_posted();
        assert!(
            posted
                .iter()
                .any(|text| text.ends_with("is now monitor rule 2.")),
            "{posted:?}"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    /// A row button draws its symbol alone, as the tree declares it (a symbol and no text,
    /// pages/rules.rs), and is named by the sentence, which a screen reader speaks.
    fn the_row_buttons_draw_a_symbol_and_are_named_by_the_sentence(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            area_rules_model(),
            Rc::new(area_rules_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let window = present(&adapter, mtm, SectionId::Rules);
        let content = window.contentView().expect("content");
        let app = [("app", "com.example.first".to_owned())];
        let rule = [(
            "rule",
            "com.example.first · all windows → Open on Workspace 1".to_owned(),
        )];
        for (long, args) in [
            ("ui-rules-edit-for", &app),
            ("ui-rules-remove-for", &app),
            ("ui-rules-move-earlier", &rule),
            ("ui-rules-move-later", &rule),
        ] {
            let sentence = localizer.text_with_pairs(long, args);
            let button = labelled(&content, &sentence)
                .unwrap_or_else(|| panic!("the rule row offers no \"{sentence}\""));
            assert!(
                button.title().to_string().is_empty()
                    && button.image().is_some()
                    && button.imagePosition() == NSCellImagePosition::ImageOnly,
                "\"{sentence}\" draws its symbol alone: title={:?}, image={}, position={:?}",
                button.title().to_string(),
                button.image().is_some(),
                button.imagePosition()
            );
        }
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "the_rules_editor_grows_with_what_it_adds",
                Box::new(move || the_rules_editor_grows_with_what_it_adds(mtm)),
            ),
            (
                "a_rule_written_by_hand_offers_an_edit_button",
                Box::new(move || a_rule_written_by_hand_offers_an_edit_button(mtm)),
            ),
            (
                "the_small_windows_field_and_switch_share_a_row",
                Box::new(move || the_small_windows_field_and_switch_share_a_row(mtm)),
            ),
            (
                "cancel_returns_the_focus_to_the_opener_in_silence",
                Box::new(move || cancel_returns_the_focus_to_the_opener_in_silence(mtm)),
            ),
            (
                "removing_a_rule_says_so",
                Box::new(move || removing_a_rule_says_so(mtm)),
            ),
            (
                "a_removed_rule_never_hands_the_focus_to_the_next_remove",
                Box::new(move || a_removed_rule_never_hands_the_focus_to_the_next_remove(mtm)),
            ),
            (
                "removed_rule_toast_expires",
                Box::new(move || removed_rule_toast_expires(mtm)),
            ),
            (
                "undo_puts_the_focus_on_the_pencil_of_the_restored_rule",
                Box::new(move || undo_puts_the_focus_on_the_pencil_of_the_restored_rule(mtm)),
            ),
            (
                "undo_of_a_rule_written_by_hand_keeps_the_focus_in_its_row",
                Box::new(move || undo_of_a_rule_written_by_hand_keeps_the_focus_in_its_row(mtm)),
            ),
            (
                "the_row_buttons_draw_a_symbol_and_are_named_by_the_sentence",
                Box::new(move || the_row_buttons_draw_a_symbol_and_are_named_by_the_sentence(mtm)),
            ),
            (
                "option_and_an_arrow_move_the_rule_that_holds_the_focus",
                Box::new(move || option_and_an_arrow_move_the_rule_that_holds_the_focus(mtm)),
            ),
            (
                "a_moved_monitor_rule_is_announced_as_one",
                Box::new(move || a_moved_monitor_rule_is_announced_as_one(mtm)),
            ),
        ];
        let mut failed = Vec::new();
        for (name, run) in &tests {
            if !run_case(mtm, name, run) {
                failed.push(*name);
            }
        }
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
