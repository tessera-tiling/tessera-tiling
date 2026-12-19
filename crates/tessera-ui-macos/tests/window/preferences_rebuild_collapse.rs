// SPDX-License-Identifier: GPL-3.0-or-later
//! A preferences window rebuilt with a different set of rows (a reload that adds a floating
//! rule) and then edited must not touch the views of the window it replaced. The overlay rows
//! of the Application page hide with layout constraints on a wrapper view; those constraints
//! do not keep the wrapper alive, so a constraint left from the old window activated after the
//! old window is gone messages a freed view and the process dies with SIGTRAP (a pointer
//! authentication trap). A crash fails this test: the runner never prints its "ok".
//!
//! `harness = false`: the window is `NSView`s that only exist on the process main thread. It
//! is made transparent and click-through before the run loop can draw it and closed at the end.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_rebuild_collapse_support.rs");
    use crate::common::find;

    /// Every visible view under `view` that satisfies `matches`, in tree order.
    fn find_all(view: &NSView, matches: &dyn Fn(&NSView) -> bool, out: &mut Vec<Retained<NSView>>) {
        crate::common::walk(view, &mut |found| {
            if !found.isHiddenOrHasHiddenAncestor() && matches(found) {
                out.push(found.retain());
            }
        });
    }

    fn an_edit_after_a_rebuild_with_more_rows_leaves_the_old_window_alone(mtm: MainThreadMarker) {
        let rules = Rc::new(Cell::new(0));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(0),
            Rc::new({
                let rules = Rc::clone(&rules);
                move || model(rules.get())
            }),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        autoreleasepool(|_| {
            present(&adapter, mtm, SectionId::Application);
        });
        // The reload: a rule more, so every row after the rules moves down a slot.
        rules.set(3);
        autoreleasepool(|_| adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION));
        let failures = adapter.take_failures();
        assert!(
            failures.is_empty(),
            "the window was not rebuilt: {failures:?}"
        );
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the rebuilt window is on screen");
        // The replaced window and its views are released.
        for _ in 0..10 {
            autoreleasepool(|_| spin());
        }
        let label = Localizer::with_locale("en").text("ui-button-test-notification");
        let content = window.contentView().expect("the window has content");
        let button = find(&content, &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == label)
        })
        .unwrap_or_else(|| panic!("the Application page offers no \"{label}\""));
        let button = button.downcast::<NSButton>().expect("a button");
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin();
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the click failed: {failures:?}");
        assert!(window.isVisible(), "the click leaves the window open");
        window.close();
    }

    /// A page asked for while the window is open (the tray's "Open <page>") is selected in
    /// that window: it is neither closed nor built again. (The permissions page is listed only
    /// while the real Accessibility grant is missing, so its action is not asserted here.)
    fn a_page_action_selects_the_page_in_the_open_window(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(0),
            Rc::new(|| model(0)),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = autoreleasepool(|_| present(&adapter, mtm, SectionId::Application));
        let localizer = Localizer::with_locale("en");
        let action = preferences_page_action(SectionId::About);
        let title = SectionId::About.title(&localizer);
        autoreleasepool(|_| adapter.activate_action(&action));
        spin();
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "{action}: {failures:?}");
        let shown: Vec<_> = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|window| window.isVisible())
            .collect();
        assert_eq!(shown.len(), 1, "{action}: one window is shown");
        assert!(
            std::ptr::eq(&*shown[0], &*window),
            "{action}: the open window is kept, not rebuilt"
        );
        assert_eq!(window.title().to_string(), title, "{action}: its page");
        window.close();
    }

    /// A notification style chosen from the keyboard builds the
    /// page again with the rows of the new channel, in the same window: the focus comes back to
    /// the style radios of the new page (their first option), not to the language selector; the
    /// page stays scrolled where it was; the "Saved." the edit floated is over the window.
    fn a_style_change_keeps_the_focus_on_its_radios(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(0),
            Rc::new(|| model(0)),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = autoreleasepool(|_| present(&adapter, mtm, SectionId::Application));
        // The style is the page's one radio group: its buttons are named by the two channels.
        let localizer = Localizer::with_locale("en");
        // The terms the page is built from: the model's, as the window shows them.
        let terms = model(0).general.terms;
        let names: Vec<String> = [
            tessera_settings::NotificationStyle::System,
            tessera_settings::NotificationStyle::Hud,
        ]
        .map(|style| localizer.text(notification_style_message_id_on(style, terms, None)))
        .into();
        let is_radio = |view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| names.contains(&button.title().to_string()))
        };
        // A window too short for the page, so that the page scrolls.
        window.setFrame_display(
            NSRect::new(
                window.frame().origin,
                NSSize::new(window.frame().size.width, 420.0),
            ),
            false,
        );
        let content = window.contentView().expect("the window has content");
        for _ in 0..5 {
            autoreleasepool(|_| spin());
            content.layoutSubtreeIfNeeded();
        }
        let mut radios = Vec::new();
        find_all(&content, &is_radio, &mut radios);
        let frame = window.frame();
        let scroll = radios[0]
            .enclosingScrollView()
            .expect("the style radios are on a scrolling page");
        let clip = scroll.contentView();
        let document = scroll.documentView().expect("the page has a document");
        let reach = document.frame().size.height - clip.bounds().size.height;
        assert!(reach > 40.0, "the page overflows the window by {reach}");
        clip.scrollToPoint(NSPoint::new(0.0, 40.0));
        scroll.reflectScrolledClipView(&clip);
        let chosen = radios
            .iter()
            .filter_map(|radio| radio.downcast_ref::<NSButton>())
            .find(|radio| radio.state() == 0)
            .unwrap_or_else(|| panic!("the Application page has no unchosen style radio"));
        assert!(
            window.makeFirstResponder(Some(chosen)),
            "a style radio takes the focus"
        );
        // Focusing scrolls a radio into view: the position the page has now is the one it keeps.
        let scrolled_to = clip.bounds().origin.y;
        assert!(scrolled_to > 0.0, "the page is scrolled: {scrolled_to}");
        // SAFETY: a radio of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { chosen.performClick(None) });
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the rebuild failed: {failures:?}");
        let after = shown(mtm);
        assert_eq!(after.len(), 1, "one preferences window is shown");
        let rebuilt = after[0].clone();
        assert!(
            std::ptr::eq(&*rebuilt, &*window),
            "the style change keeps the window"
        );
        assert_eq!(rebuilt.frame(), frame, "the window keeps its frame");
        let focus = rebuilt.firstResponder();
        assert!(
            focus
                .as_deref()
                .and_then(|focus| focus.downcast_ref::<NSView>())
                .is_some_and(is_radio),
            "the focus is back on the style radios of the rebuilt window"
        );
        // The page the radios are on is the one that was updated in place, and it is as scrolled.
        let mut now = Vec::new();
        find_all(
            &rebuilt.contentView().expect("the window has content"),
            &is_radio,
            &mut now,
        );
        let scrolled = now[0]
            .enclosingScrollView()
            .expect("the style radios are on a scrolling page");
        assert!(
            std::ptr::eq(&*scrolled, &*scroll),
            "the page was updated in place"
        );
        let offset = scrolled.contentView().bounds().origin.y;
        assert!(
            (offset - scrolled_to).abs() < 1.0,
            "the page keeps its scroll position: {offset}, was {scrolled_to}"
        );
        rebuilt.close();
    }

    /// A reload (a monitor plugged in, `tessera service reload`) while the rule editor is
    /// open waits for it: the editor and its draft stay, and the window is built again from
    /// the session once the editor closes (`save`, else cancel), only once and as the reload
    /// asked: in place, on its page, the focus left alone.
    fn a_reload_waits_for_the_open_rule_editor(mtm: MainThreadMarker, save: bool) {
        let draft = "com.example.draft";
        let rules = Rc::new(Cell::new(0));
        let saved = Rc::new(Cell::new(false));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(0),
            Rc::new({
                let rules = Rc::clone(&rules);
                let saved = Rc::clone(&saved);
                move || {
                    let mut model = model(rules.get());
                    if saved.get() {
                        model
                            .floating
                            .applications
                            .push(tessera_settings::FloatingBundle {
                                bundle_id: draft.to_owned(),
                                window_titles: Vec::new(),
                                enabled: true,
                                open_in_main: false,
                                sticky: false,
                                open_fullscreen: false,
                                float_placement: None,
                            });
                    }
                    model
                }
            }),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new({
                let saved = Rc::clone(&saved);
                move |_: PreferencesChange| {
                    saved.set(true);
                    Ok(())
                }
            }),
        );
        let localizer = Localizer::with_locale("en");
        let window = autoreleasepool(|_| present(&adapter, mtm, SectionId::Rules));
        window.makeKeyWindow();
        let content = window.contentView().expect("the window has content");
        let new_rule = localizer.text("ui-rules-new");
        let button = titled(&content, &new_rule)
            .unwrap_or_else(|| panic!("the Rules page offers no \"{new_rule}\""));
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin();
        let sheet = editor(mtm).expect("the rule editor is open");
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        let field = editor_field(&sheet);
        field.setStringValue(&NSString::from_str(draft));
        // The box reports at every keystroke: its delegate answers `controlTextDidChange:`.
        let delegate = field.delegate().expect("the field has a delegate");
        // SAFETY: the notification names the field it comes from, as AppKit sends it after a
        // keystroke; the delegate of the box answers it.
        let _: () = unsafe {
            let edit = NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(&field),
            );
            msg_send![&*delegate, controlTextDidChange: &*edit]
        };

        // Two reloads meet the open editor: the session now holds a rule more.
        rules.set(1);
        for _ in 0..2 {
            autoreleasepool(|_| adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION));
            spin();
        }
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the reload failed: {failures:?}");
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let sheet = editor(mtm).expect("the rule editor survives the reload");
        assert_eq!(
            editor_field(&sheet).stringValue().to_string(),
            draft,
            "the draft survives the reload"
        );
        assert!(
            shown(mtm)
                .iter()
                .any(|shown| std::ptr::eq(&**shown, &*window)),
            "the window under the editor is kept while it is open"
        );

        // Closing the editor runs the reload that waited for it.
        let close = localizer.text(if save {
            "ui-rule-editor-save"
        } else {
            "ui-rule-editor-cancel"
        });
        let content = sheet.contentView().expect("the editor has content");
        let button =
            titled(&content, &close).unwrap_or_else(|| panic!("the editor offers no \"{close}\""));
        // SAFETY: a button of the editor, on the main thread; its action is the editor's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the rebuild failed: {failures:?}");
        assert!(editor(mtm).is_none(), "the editor is closed");
        let after = shown(mtm);
        assert_eq!(after.len(), 1, "one preferences window is shown");
        let rebuilt = after[0].clone();
        assert!(
            std::ptr::eq(&*rebuilt, &*window),
            "the page is built again once the editor closes, in the window that was on screen"
        );
        let content = rebuilt
            .contentViewController()
            .expect("the window has content");
        assert_eq!(
            rebuilt.title().to_string(),
            SectionId::Rules.title(&localizer),
            "the rebuilt window stays on the Rules page"
        );
        let language = localizer.text("ui-label-language");
        let focus = rebuilt.firstResponder();
        assert!(
            !focus
                .as_deref()
                .and_then(|focus| focus.downcast_ref::<NSPopUpButton>())
                .is_some_and(|popup| popup
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == language)),
            "the replayed reload leaves the focus alone, not on \"{language}\""
        );
        let shows = |text: &str| {
            find(&rebuilt.contentView().expect("content"), &|view| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|label| label.stringValue().to_string().contains(text))
            })
            .is_some()
        };
        let rule = "com.example.rule0";
        assert!(
            shows(rule),
            "the rebuilt window shows the session's new rule \"{rule}\""
        );
        assert_eq!(saved.get(), save, "only Save sends the rule");
        assert_eq!(
            shows(draft),
            save,
            "the rebuilt window shows the saved rule \"{draft}\" only when it was saved"
        );
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let still = shown(mtm);
        assert!(
            still.len() == 1
                && std::ptr::eq(&*still[0], &*rebuilt)
                && still[0]
                    .contentViewController()
                    .is_some_and(|now| std::ptr::eq(&*now, &*content)),
            "the two reloads build the window once"
        );
        rebuilt.close();
    }

    /// A window left stale before the rule editor opened, then asked for again (the tray's
    /// Preferences) while the editor is open, is only presented: the editor and its draft
    /// stay, and closing the editor leaves the window as it was (a changed model refreshes the page
    /// in place; only a new language builds the window again).
    fn an_open_over_the_rule_editor_keeps_a_stale_window(mtm: MainThreadMarker) {
        let draft = "com.example.draft";
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(0),
            Rc::new(|| model(0)),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let localizer = Localizer::with_locale("en");
        let window = autoreleasepool(|_| present(&adapter, mtm, SectionId::Rules));
        tessera_ui_macos::mark_stale_for_test();
        let content = window.contentView().expect("the window has content");
        let new_rule = localizer.text("ui-rules-new");
        let button = titled(&content, &new_rule).expect("the Rules page offers a new rule");
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin();
        let sheet = editor(mtm).expect("the rule editor is open");
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        editor_field(&sheet).setStringValue(&NSString::from_str(draft));

        autoreleasepool(|_| adapter.activate_action(tessera_ui::PREFERENCES_ACTION));
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the open failed: {failures:?}");
        let sheet = editor(mtm).expect("the rule editor survives the open");
        assert_eq!(
            editor_field(&sheet).stringValue().to_string(),
            draft,
            "the draft survives the open"
        );
        assert!(
            shown(mtm)
                .iter()
                .any(|shown| std::ptr::eq(&**shown, &*window)),
            "the stale window is kept while the editor is open"
        );

        let cancel = localizer.text("ui-rule-editor-cancel");
        let content = sheet.contentView().expect("the editor has content");
        let button = titled(&content, &cancel).expect("the editor offers cancel");
        // SAFETY: a button of the editor, on the main thread; its action is the editor's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        // The core refreshes the page for a changed model: the window stays what it was.
        let after = shown(mtm);
        assert!(
            after.len() == 1 && std::ptr::eq(&*after[0], &*window),
            "one preferences window is shown, the one that was on screen"
        );
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "an_edit_after_a_rebuild_with_more_rows_leaves_the_old_window_alone",
                Box::new(move || {
                    an_edit_after_a_rebuild_with_more_rows_leaves_the_old_window_alone(mtm)
                }),
            ),
            (
                "a_page_action_selects_the_page_in_the_open_window",
                Box::new(move || a_page_action_selects_the_page_in_the_open_window(mtm)),
            ),
            (
                "a_style_change_keeps_the_focus_on_its_radios",
                Box::new(move || a_style_change_keeps_the_focus_on_its_radios(mtm)),
            ),
            (
                "a_reload_waits_for_the_open_rule_editor (cancel)",
                Box::new(move || a_reload_waits_for_the_open_rule_editor(mtm, false)),
            ),
            (
                "a_reload_waits_for_the_open_rule_editor (save)",
                Box::new(move || a_reload_waits_for_the_open_rule_editor(mtm, true)),
            ),
            (
                "an_open_over_the_rule_editor_keeps_a_stale_window",
                Box::new(move || an_open_over_the_rule_editor_keeps_a_stale_window(mtm)),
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
