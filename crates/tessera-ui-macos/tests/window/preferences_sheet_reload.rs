// SPDX-License-Identifier: GPL-3.0-or-later
//! A reload that comes while the "Restore layouts" confirmation is open leaves the window and
//! the question as they are, and the question is answered with Escape.
//!
//! `harness = false`: the window is `NSView`s that only exist on the process main thread. It
//! is made transparent and click-through before the run loop can draw it and closed at the end.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSScrollView};
    use objc2_core_foundation::CGPoint;
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui_tables::macos::AppKitTable;

    include!("preferences_rebuild_collapse_support.rs");

    /// A reload that comes while the "Restore layouts" confirmation is open leaves the window
    /// as it is; Escape answers the confirmation.
    fn a_reload_waits_for_the_second_sheet(mtm: MainThreadMarker) {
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
        let window = autoreleasepool(|_| present(&adapter, mtm, SectionId::Rules));
        window.makeKeyWindow();
        // The tray asks to restore the layouts while the editor is open: AppKit queues the alert.
        rules.set(1);
        autoreleasepool(|_| adapter.activate_action(tessera_ui::RESET_LAYOUTS_ACTION));
        autoreleasepool(|_| adapter.activate_action(tessera_ui::PREFERENCES_RELOADED_ACTION));
        spin();
        let before = window
            .contentViewController()
            .expect("the window has content");

        spin();
        let alert = window
            .attachedSheet()
            .expect("the confirmation takes the window once the editor is gone");
        crate::common::make_invisible(&alert);
        let during = window
            .contentViewController()
            .expect("the window has content");
        assert!(
            std::ptr::eq(&*before, &*during),
            "the reload waits while the confirmation is on the window"
        );

        // The reader answers the question with Escape, which presses the button its node names.
        let escape = NSString::from_str("\u{1b}");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            CGPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            alert.windowNumber(),
            None,
            &escape,
            &escape,
            false,
            53,
        )
        .expect("an Escape key event");
        autoreleasepool(|_| alert.sendEvent(&event));
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        assert!(
            window.attachedSheet().is_none(),
            "Escape answers the confirmation"
        );
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the rebuild failed: {failures:?}");
        let after = window
            .contentViewController()
            .expect("the window has content");
        // A reload refreshes the page the core holds: no window is built for it.
        assert!(
            std::ptr::eq(&*before, &*after),
            "the reload leaves the window as it was"
        );
        window.close();
    }

    /// The rule editor is a sheet of the Preferences window. The footer the core holds at the
    /// foot of that surface stands at the foot of the sheet, with the padding the core
    /// declares under it, while the content above it scrolls.
    fn the_editor_footer_keeps_its_padding_while_the_sheet_scrolls(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(0),
            Rc::new(|| model(0)),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        // The narrow window the compact form uses.
        let compact = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width();
        adapter.set_work_area_width_for_test(Some(compact));
        autoreleasepool(|_| adapter.activate_action(&preferences_page_action(SectionId::Rules)));
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        // A short window: the editor's content does not fit and the sheet scrolls it.
        window.setContentSize(objc2_foundation::NSSize::new(f64::from(compact), 300.0));
        crate::common::settle(&window);
        let content = window.contentView().expect("the window has content");
        let localizer = Localizer::with_locale("en");
        let new_rule = localizer.text("ui-rules-new");
        let button = titled(&content, &new_rule)
            .unwrap_or_else(|| panic!("the Rules page offers no \"{new_rule}\""));
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        for _ in 0..5 {
            autoreleasepool(|_| spin());
        }
        let sheet = editor(mtm).expect("the rule editor is open");
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        crate::common::settle(&sheet);
        let sheet_content = sheet.contentView().expect("the editor has content");
        // The sheet scrolls its content: the document is taller than the area that shows it.
        let scroll = sheet_content
            .subviews()
            .iter()
            .find_map(|view| view.downcast::<NSScrollView>().ok())
            .expect("the editor scrolls its content");
        let document = scroll.documentView().expect("the scroll holds a document");
        let clip = scroll.contentView();
        assert!(
            document.frame().size.height > clip.frame().size.height,
            "the editor's content does not fit the sheet"
        );
        // The sheet scrolls its content to its top.
        clip.scrollToPoint(CGPoint::new(0.0, 0.0));
        crate::common::settle(&sheet);
        // The footer is the row of buttons the core holds at the foot of the surface.
        let cancel = localizer.text("ui-rule-editor-cancel");
        let button = titled(&sheet_content, &cancel)
            .unwrap_or_else(|| panic!("the editor offers no \"{cancel}\""));
        // SAFETY: the button is on screen, on the main thread; the row that holds it lives
        // as long as the sheet does.
        let footer = unsafe { button.superview() }.expect("the buttons stand in the footer");
        // The content's origin is at its bottom: the footer's bottom stands that many
        // points above the foot of the sheet.
        let frame = footer.convertRect_toView(footer.bounds(), Some(&sheet_content));
        let gap = frame.origin.y;
        // The padding the core declares under the footer of the editor.
        let pad = f64::from(AppKitTable.spacing(Spacing::Page));
        assert!(
            (gap - pad).abs() <= 1.0,
            "the footer stands one padding above the foot of the sheet: {gap} instead of {pad}"
        );
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "a_reload_waits_for_the_second_sheet",
                Box::new(move || a_reload_waits_for_the_second_sheet(mtm)),
            ),
            (
                "the_editor_footer_keeps_its_padding_while_the_sheet_scrolls",
                Box::new(move || the_editor_footer_keeps_its_padding_while_the_sheet_scrolls(mtm)),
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
