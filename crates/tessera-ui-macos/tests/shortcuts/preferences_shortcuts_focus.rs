// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page as the tree of `tessera-ui` declares it, realized in AppKit: the filter is a
//! segmented control (the default is "Main", and a search selects no segment), one list holds the
//! rows the filter keeps, each row is the command name and the recorder of its combination, and
//! a search hit on a row the filter drops brings the row back and focuses its recorder.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_shortcuts_page_support.rs");

    /// A search hit on a command whose row the page's filter and search text drop shows that
    /// row again (filter All, search cleared) and focuses the recorder that is on the page now.
    fn a_hit_on_a_filtered_row_shows_it_and_focuses_its_recorder(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let content = content_of(&window);
        let page = page_of(&content);
        let name = names(&page).remove(0);
        let listed = |page: &NSView| names(page).contains(&name);
        // Conflicts is the last segment, and the default model has none.
        pick(&page, &text("ui-shortcuts-group-conflicts"));
        assert!(!listed(&page), "the Conflicts filter keeps \"{name}\"");
        let search = page_search(&page);
        commit(&search, "zzz-no-such-command");
        assert!(!listed(&page), "the page search keeps \"{name}\"");

        search_and_pick(&window, &name, &name);
        spin();
        // The hit opens the page afresh: the core's page has no filter, and the window mounts
        // its views anew.
        let page = page_of(&content_of(&window));
        let search = page_search(&page);
        assert!(listed(&page), "the hit on \"{name}\" leaves its row out");
        assert_eq!(
            search.stringValue().to_string(),
            "",
            "the hit leaves the page search text that dropped the row"
        );
        let live = recorders(&page)
            .into_iter()
            .find(|recorder| name_of(recorder) == name)
            .expect("the row has its recorder");
        let focused = window.firstResponder().is_some_and(|focus| {
            std::ptr::eq(
                &*focus as *const _ as *const u8,
                &*live as *const _ as *const u8,
            )
        });
        assert!(
            focused,
            "the focus is not on the recorder of \"{name}\" that is on the page"
        );
        window.close();
    }

    /// The window opens with the focus off the search box, and ⌘K gives it to the box.
    fn the_search_takes_the_focus_only_from_command_k(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let content = content_of(&window);
        let search = window_search(&content);
        assert!(
            !focus_is_in(&window, &search),
            "the search box has the focus on opening"
        );
        let command_k = find(&content, &|view| {
            view.downcast_ref::<NSButton>().is_some_and(|button| {
                button.keyEquivalent().to_string() == "k"
                    && button
                        .keyEquivalentModifierMask()
                        .contains(NSEventModifierFlags::Command)
            })
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .expect("a hidden button answers ⌘K");
        // SAFETY: a plain click on a live button; the sender is none.
        unsafe { command_k.performClick(None) };
        spin();
        assert!(
            focus_is_in(&window, &search),
            "⌘K does not focus the search box"
        );
        window.close();
    }

    fn the_search_key_does_not_interrupt_a_recording(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let content = content_of(&window);
        let search = window_search(&content);
        let command_k = find(&content, &|view| {
            view.downcast_ref::<NSButton>().is_some_and(|button| {
                button.keyEquivalent().to_string() == "k"
                    && button
                        .keyEquivalentModifierMask()
                        .contains(NSEventModifierFlags::Command)
            })
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .expect("a hidden button answers Command-K");
        let recorder = recorders(&page_of(&content)).remove(0);
        press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
        assert_eq!(caps_of(&recorder), vec![recorder_prompt()]);
        // SAFETY: the button is live and this test owns the AppKit main thread.
        unsafe { command_k.performClick(None) };
        spin();
        assert!(
            !focus_is_in(&window, &search),
            "search stole focus from the recorder"
        );
        assert_eq!(caps_of(&recorder), vec![recorder_prompt()]);
        press(&control(&recorder, &text("ui-shortcut-cancel")).expect("a Cancel button"));
        window.close();
    }

    /// The hit list goes away when the app resigns active while the window holds no keys.
    /// There is no "list stays" control: an Accessory app cannot give its window the keys
    /// (`makeKeyAndOrderFront` leaves `isKeyWindow` false), so only the dismissal is asserted.
    fn the_hit_list_goes_away_when_the_window_loses_the_keys(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let content = content_of(&window);
        let name = names(&page_of(&content)).remove(0);
        type_in(&window_search(&content), &name);
        spin();
        assert!(hit_list(&window).is_some(), "the search lists no hit");

        // SAFETY: an AppKit constant.
        let resign = unsafe { NSApplicationDidResignActiveNotification };
        // SAFETY: the app's observers take the notification with no sender, as AppKit posts it.
        unsafe { NSNotificationCenter::defaultCenter().postNotificationName_object(resign, None) };
        // The check runs on a timer a turn later: give the loop a moment, not one fixed turn.
        for _ in 0..20 {
            if hit_list(&window).is_none() {
                break;
            }
            spin();
        }
        assert!(
            hit_list(&window).is_none(),
            "the hit list stays after the window loses the keys"
        );
        window.close();
    }

    /// The menu of a row draws the short text "More…"; a screen reader speaks the sentence
    /// that names the command.
    fn the_more_menu_of_a_row_draws_its_short_label_and_is_named_by_the_sentence(
        mtm: MainThreadMarker,
    ) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let shown = recorders(&page);
        assert!(!shown.is_empty(), "the Main filter shows no row");
        for recorder in shown {
            let name = name_of(&recorder);
            let sentence = Localizer::with_locale("en")
                .text_with_pairs("ui-shortcut-more-for", &[("action", name.clone())]);
            let menu = find(&row_of(&recorder), &|view| {
                view.downcast_ref::<NSPopUpButton>().is_some_and(|popup| {
                    popup
                        .accessibilityLabel()
                        .is_some_and(|label| label.to_string() == sentence)
                })
            })
            .and_then(|view| view.downcast::<NSPopUpButton>().ok())
            .unwrap_or_else(|| panic!("the row of \"{name}\" offers no \"{sentence}\""));
            assert_eq!(
                menu.title().to_string(),
                text("ui-shortcuts-more"),
                "\"{sentence}\" draws the short text"
            );
            // A pull-down draws its item 0 as its title and never offers it: the options are
            // the items after it, and the short text is none of them.
            assert!(menu.pullsDown(), "\"{sentence}\" is a pull-down");
            let titles: Vec<String> = menu
                .itemTitles()
                .iter()
                .map(|title| title.to_string())
                .collect();
            assert_eq!(
                titles.len(),
                3,
                "the title, then the two options: {titles:?}"
            );
            assert!(
                !titles[1..].contains(&text("ui-shortcuts-more")),
                "the text is no option of the menu: {titles:?}"
            );
        }
        window.close();
    }

    /// Picking an option of the menu leaves "More…" on the closed pop-up: the title is the
    /// node's text and not the item picked.
    fn picking_an_option_of_the_more_menu_leaves_its_short_text(mtm: MainThreadMarker) {
        // The first row's menu, which offers Restore and Disable.
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let recorder = recorders(&page).remove(0);
        let menu = find(&row_of(&recorder), &|view| {
            view.downcast_ref::<NSPopUpButton>().is_some()
        })
        .and_then(|view| view.downcast::<NSPopUpButton>().ok())
        .expect("the row offers its More menu");
        let more = text("ui-shortcuts-more");
        assert_eq!(menu.title().to_string(), more);
        let inner = menu.menu().expect("a pop-up has its menu");
        inner.performActionForItemAtIndex(1);
        assert_eq!(
            menu.title().to_string(),
            more,
            "the pick put its own title on the closed pop-up"
        );
        window.close();
    }

    /// Recording the combination a command already holds changes nothing: the caps come back
    /// and the prompt does not stay.
    fn recording_the_held_combination_brings_the_caps_back(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts_with(mtm, model_with_one_chord);
        let page = page_of(&content_of(&window));
        let prompt = recorder_prompt();
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        assert_ne!(before, vec![prompt.clone()], "an idle row shows its caps");
        press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
        assert_eq!(caps_of(&recorder), vec![prompt.clone()]);
        let field = sheet_recorder(&window);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            NSEventModifierFlags::Control
                | NSEventModifierFlags::Option
                | NSEventModifierFlags::Shift
                | NSEventModifierFlags::Command,
            0.0,
            window.windowNumber(),
            None,
            &NSString::from_str(""),
            &NSString::from_str(""),
            false,
            90,
        )
        .expect("a key event");
        field
            .downcast_ref::<NSButton>()
            .expect("the recorder is a button")
            .keyDown(&event);
        spin();
        assert_eq!(
            caps_of(&recorder),
            before,
            "the caps did not come back after the held combination"
        );
        window.close();
    }

    /// Recording a key of the main menu (Command-Q) sends nothing to the session and tells
    /// the reader the system keeps the combination.
    fn recording_a_main_menu_key_is_refused_before_it_is_sent(mtm: MainThreadMarker) {
        let sent = Rc::new(RefCell::new(Vec::<PreferencesChange>::new()));
        let sink = Rc::clone(&sent);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            default_model(),
            Rc::new(default_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        spin();
        let page = page_of(&content_of(&window));
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        let refusal = text("ui-shortcut-collision-system");
        assert!(shown_field(&page, &refusal).is_none());
        press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
        let field = sheet_recorder(&window);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            NSEventModifierFlags::Command,
            0.0,
            window.windowNumber(),
            None,
            &NSString::from_str("q"),
            &NSString::from_str("q"),
            false,
            12,
        )
        .expect("a key event");
        field
            .downcast_ref::<NSButton>()
            .expect("the recorder is a button")
            .keyDown(&event);
        spin();
        assert!(
            sent.borrow().is_empty(),
            "a reserved combination reached the session: {:?}",
            sent.borrow()
        );
        assert!(
            shown_field(&page_of(&content_of(&window)), &refusal).is_some(),
            "the row does not say the system keeps the combination"
        );
        assert_eq!(
            caps_of(&recorders(&page_of(&content_of(&window))).remove(0)),
            before,
            "the row keeps its confirmed combination"
        );
        window.close();
    }

    /// Escape while a row records goes to the core, which drops the refusal under that row:
    /// the library keeps no rule of its own about what Escape drops.
    fn escape_while_recording_goes_to_the_core(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let refusal = text("ui-shortcut-collision-system");
        let key = |flags: NSEventModifierFlags, characters: &str, code: u16| {
            NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                NSEventType::KeyDown,
                NSPoint::ZERO,
                flags,
                0.0,
                window.windowNumber(),
                None,
                &NSString::from_str(characters),
                &NSString::from_str(characters),
                false,
                code,
            )
            .expect("a key event")
        };
        let start = || {
            let recorder = recorders(&page_of(&content_of(&window))).remove(0);
            press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
            sheet_recorder(&window)
        };
        // Command-Q is the main menu's: the row says the system keeps it.
        start()
            .downcast_ref::<NSButton>()
            .expect("the recorder is a button")
            .keyDown(&key(NSEventModifierFlags::Command, "q", 12));
        spin();
        assert!(
            shown_field(&page_of(&content_of(&window)), &refusal).is_some(),
            "the row does not say the system keeps the combination"
        );
        let field = start();
        field
            .downcast_ref::<NSButton>()
            .expect("the recorder is a button")
            .keyDown(&key(NSEventModifierFlags::empty(), "\u{1b}", 53));
        spin();
        assert!(
            shown_field(&page_of(&content_of(&window)), &refusal).is_none(),
            "Escape while recording left the refusal under the row"
        );
        assert_ne!(
            caps_of(&recorders(&page_of(&content_of(&window))).remove(0)),
            vec![recorder_prompt()],
            "the recorder still shows its prompt after Escape"
        );
        window.close();
    }

    /// A key that reaches a recorder while nothing records is no combination: nothing is
    /// sent and the caps stay what the tree holds.
    fn no_combination_is_captured_outside_recording(mtm: MainThreadMarker) {
        let sent = Rc::new(RefCell::new(Vec::<PreferencesChange>::new()));
        let sink = Rc::clone(&sent);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            default_model(),
            Rc::new(default_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(move |change: PreferencesChange| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        spin();
        let page = page_of(&content_of(&window));
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            NSEventModifierFlags::Control,
            0.0,
            window.windowNumber(),
            None,
            &NSString::from_str("a"),
            &NSString::from_str("a"),
            false,
            0,
        )
        .expect("a key event");
        recorder.keyDown(&event);
        spin();
        assert!(
            sent.borrow().is_empty(),
            "a key outside recording reached the session: {:?}",
            sent.borrow()
        );
        assert_eq!(
            caps_of(&recorder),
            before,
            "a key outside recording changed the caps"
        );
        window.close();
    }

    /// The tree opens the page with its title as a heading; the window title already names
    /// the page, so the page draws no second title (the window's level-1 heading is the one
    /// VoiceOver lists).
    fn the_page_title_of_the_tree_is_not_drawn_under_the_window_title(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let title = text("ui-tab-shortcuts");
        assert!(
            shown_field(&page, &title).is_none(),
            "the page draws \"{title}\" a second time"
        );
        window.close();
    }

    /// The recorder, "Change" and "More…" of a row stand on one line, in that order.
    fn the_controls_of_a_row_stand_on_one_line(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let content = content_of(&window);
        let page = page_of(&content);
        for recorder in recorders(&page) {
            let change: Retained<NSView> = Retained::into_super(Retained::into_super(
                control(&recorder, &text("ui-shortcut-change")).expect("a Change button"),
            ));
            let more = more_of(&recorder).expect("a More menu");
            let line = [recorder.clone(), change, more]
                .map(|view| content.convertRect_fromView(view.bounds(), Some(&view)));
            let mid = |rect: objc2_foundation::NSRect| rect.origin.y + rect.size.height / 2.0;
            for rect in &line[1..] {
                assert!((mid(*rect) - mid(line[0])).abs() <= 1.0, "{line:?}");
            }
            assert!(
                line[0].origin.x < line[1].origin.x && line[1].origin.x < line[2].origin.x,
                "{line:?}"
            );
        }
        window.close();
    }

    /// "Change" starts the recording in the recorder, which takes the focus; while it records
    /// "Cancel" stands in place of "Change" and "More…", and pressing it brings the caps back.
    fn change_records_and_cancel_ends_it(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
        assert_eq!(caps_of(&recorder), vec![recorder_prompt()]);
        let focused = window
            .firstResponder()
            .is_some_and(|focus| std::ptr::addr_eq(&*focus, &*recorder));
        assert!(focused, "the recorder takes the focus");
        assert_eq!(recorder.focusRingMaskBounds(), recorder.bounds());
        assert!(control(&recorder, &text("ui-shortcut-change")).is_none());
        assert!(more_of(&recorder).is_none(), "More shows while it records");
        press(&control(&recorder, &text("ui-shortcut-cancel")).expect("a Cancel button"));
        assert_eq!(caps_of(&recorder), before, "cancel brings the caps back");
        assert!(control(&recorder, &text("ui-shortcut-change")).is_some());
        window.close();
    }

    /// The row's recorder only shows the keycaps: its own press or focus records nothing and
    /// opens no sheet — the recording is the "Change" button's.
    fn the_row_recorder_alone_opens_no_recording(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let prompt = recorder_prompt();
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        assert_ne!(before, vec![prompt.clone()], "an idle row shows its caps");
        // SAFETY: a click on the recorder, a button of the window, on the main thread.
        unsafe {
            recorder
                .downcast_ref::<NSButton>()
                .expect("the recorder is a button")
                .performClick(None);
        }
        spin();
        window.makeFirstResponder(Some(&recorder));
        spin();
        assert_eq!(
            caps_of(&recorder),
            before,
            "the row recorder records from its own press or focus"
        );
        assert!(
            window.sheets().iter().next().is_none(),
            "the row recorder opened a sheet on its own"
        );
        window.close();
    }

    /// A chord the system keeps closes the sheet of the recording, shows the refusal under the
    /// row and gives the focus back to the row's recorder.
    fn a_refused_chord_closes_the_sheet_and_returns_the_focus(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        let refusal = text("ui-shortcut-collision-system");
        press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
        let field = sheet_recorder(&window);
        assert!(
            window.sheets().iter().next().is_some(),
            "the recording opened no sheet"
        );
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::ZERO,
            NSEventModifierFlags::Command,
            0.0,
            window.windowNumber(),
            None,
            &NSString::from_str("q"),
            &NSString::from_str("q"),
            false,
            12,
        )
        .expect("a key event");
        field
            .downcast_ref::<NSButton>()
            .expect("the recorder is a button")
            .keyDown(&event);
        spin();
        assert!(
            window.sheets().iter().next().is_none(),
            "the refused chord left its sheet open"
        );
        assert!(
            shown_field(&page_of(&content_of(&window)), &refusal).is_some(),
            "the row does not say the system keeps the combination"
        );
        assert_eq!(
            caps_of(&recorders(&page_of(&content_of(&window))).remove(0)),
            before,
            "the row does not keep its caps after the refusal"
        );
        let focused = window
            .firstResponder()
            .is_some_and(|focus| std::ptr::addr_eq(&*focus, &*recorder));
        assert!(focused, "the focus is not back on the row's recorder");
        window.close();
    }

    type Case = (&'static str, fn(MainThreadMarker));

    fn cases() -> [Case; 15] {
        [
            (
                "the_controls_of_a_row_stand_on_one_line",
                the_controls_of_a_row_stand_on_one_line,
            ),
            (
                "change_records_and_cancel_ends_it",
                change_records_and_cancel_ends_it,
            ),
            (
                "a_hit_on_a_filtered_row_shows_it_and_focuses_its_recorder",
                a_hit_on_a_filtered_row_shows_it_and_focuses_its_recorder,
            ),
            (
                "the_search_takes_the_focus_only_from_command_k",
                the_search_takes_the_focus_only_from_command_k,
            ),
            (
                "the_search_key_does_not_interrupt_a_recording",
                the_search_key_does_not_interrupt_a_recording,
            ),
            (
                "the_hit_list_goes_away_when_the_window_loses_the_keys",
                the_hit_list_goes_away_when_the_window_loses_the_keys,
            ),
            (
                "the_more_menu_of_a_row_draws_its_short_label_and_is_named_by_the_sentence",
                the_more_menu_of_a_row_draws_its_short_label_and_is_named_by_the_sentence,
            ),
            (
                "picking_an_option_of_the_more_menu_leaves_its_short_text",
                picking_an_option_of_the_more_menu_leaves_its_short_text,
            ),
            (
                "recording_the_held_combination_brings_the_caps_back",
                recording_the_held_combination_brings_the_caps_back,
            ),
            (
                "recording_a_main_menu_key_is_refused_before_it_is_sent",
                recording_a_main_menu_key_is_refused_before_it_is_sent,
            ),
            (
                "the_page_title_of_the_tree_is_not_drawn_under_the_window_title",
                the_page_title_of_the_tree_is_not_drawn_under_the_window_title,
            ),
            (
                "no_combination_is_captured_outside_recording",
                no_combination_is_captured_outside_recording,
            ),
            (
                "escape_while_recording_goes_to_the_core",
                escape_while_recording_goes_to_the_core,
            ),
            (
                "the_row_recorder_alone_opens_no_recording",
                the_row_recorder_alone_opens_no_recording,
            ),
            (
                "a_refused_chord_closes_the_sheet_and_returns_the_focus",
                a_refused_chord_closes_the_sheet_and_returns_the_focus,
            ),
        ]
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let tests = cases();
        let failed: Vec<&str> = tests
            .iter()
            .filter(|(name, case)| !run_case(mtm, name, || case(mtm)))
            .map(|(name, _)| *name)
            .collect();
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
