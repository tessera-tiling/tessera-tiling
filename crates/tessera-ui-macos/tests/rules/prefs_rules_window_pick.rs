// SPDX-License-Identifier: GPL-3.0-or-later
//! The pop-ups of the Rules page that list the open windows (the tester and the editor's
//! "pick an open window") hold one item per window, so item N is window N: two windows with
//! the same title must not collapse into one item (`addItemWithTitle:` removes an item of the
//! same title), which shifted every item after them onto another window.
//!
//! `harness = false`: AppKit views only exist on the process main thread. Needs a macOS session.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::placed;
    use crate::common::settle;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSButton, NSPopUpButton, NSView, NSWindow,
    };
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    fn adapter() -> AppKitRuntimeAdapter {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| {
                OpenWindows::Listed(vec![
                    placed("Mail", 1, 0),
                    placed("Firefox", 2, 0),
                    placed("Mail", 3, 0),
                    placed("Terminal", 4, 0),
                ])
            }),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter
    }

    fn present(adapter: &AppKitRuntimeAdapter) -> Retained<NSWindow> {
        adapter.activate_action(&preferences_page_action(SectionId::Rules));
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
        window
    }

    fn popups(view: &NSView, out: &mut Vec<Retained<NSPopUpButton>>) {
        if let Some(popup) = view.downcast_ref::<NSPopUpButton>() {
            out.push(popup.retain());
        }
        for child in view.subviews() {
            popups(&child, out);
        }
    }

    fn button_titled(view: &NSView, title: &str) -> Option<Retained<NSButton>> {
        if let Some(button) = view.downcast_ref::<NSButton>()
            && button.title().to_string() == title
        {
            return Some(button.retain());
        }
        view.subviews()
            .into_iter()
            .find_map(|child| button_titled(&child, title))
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = adapter();
        let window = present(&adapter);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let mut all = Vec::new();
        popups(&content, &mut all);
        let tester = all
            .iter()
            .find(|popup| {
                popup
                    .itemTitles()
                    .iter()
                    .any(|title| title.to_string().contains("Terminal"))
            })
            .expect("the tester pop-up lists the windows");
        let titles: Vec<String> = tester.itemTitles().iter().map(|t| t.to_string()).collect();
        assert_eq!(titles.len(), 4, "one item per window: {titles:?}");
        assert!(
            titles[3].contains("Terminal"),
            "item 3 is window 4: {titles:?}"
        );

        // The rule editor's own pop-up: the prompt, then one item per window.
        let new_rule = Localizer::with_locale("en").text("ui-rules-new");
        let button = button_titled(&content, &new_rule).expect("the Rules page offers New rule");
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        unsafe { button.performClick(None) };
        settle(&window);
        let sheet = window
            .attachedSheet()
            .expect("New rule opens the editor sheet");
        let mut in_sheet = Vec::new();
        popups(
            &sheet.contentView().expect("the editor has content"),
            &mut in_sheet,
        );
        let editor = in_sheet
            .iter()
            .find(|popup| {
                popup
                    .itemTitles()
                    .iter()
                    .any(|title| title.to_string().contains("Terminal"))
            })
            .expect("the editor pop-up lists the windows");
        let titles: Vec<String> = editor.itemTitles().iter().map(|t| t.to_string()).collect();
        // The tree's choice has one option per window and none selected (its text names the
        // choice): there is no prompt item (pages/rule_editor.rs, the `app/windows` node).
        assert_eq!(titles.len(), 4, "one item per window: {titles:?}");
        assert!(
            titles[3].contains("Terminal"),
            "item 3 is window 4: {titles:?}"
        );
        assert_eq!(editor.indexOfSelectedItem(), -1, "no window is picked yet");
        window.close();
        println!("test prefs_rules_window_pick ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
