// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor is always a sheet of the Preferences window: opened
//! from the Rules page or from "Create rule" on the Areas and windows page, with the
//! Preferences window key or with another window holding the keyboard, it hangs from the
//! Preferences window and is never a window of its own with a second title. A sheet is how the
//! system draws the panel shows over the window.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! They are made transparent and click-through before the run loop can draw them and closed at
//! the end. Needs a macOS session with a window server.
//!
//! A limit the state does not take stays in its box until Escape, which brings the confirmed
//! value back.
//!
//! What this does not prove: the look of the panel (corner radius, width); that is compared on
//! the captures.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{
        find_view, other_key_window, present, present_invisibly, run_case, spin_pooled,
    };
    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::Bool;
    use objc2::{MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSButton, NSSlider,
        NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::NSString;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{
        OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel, WindowPlacement,
        WorkspaceLayoutRow,
    };
    use tessera_ui_macos::AppKitRuntimeAdapter;

    const APP: &str = "com.example.rule";

    fn button_where(
        view: &NSView,
        matches: &dyn Fn(&NSButton) -> bool,
    ) -> Option<Retained<NSButton>> {
        find_view(view, &|view| {
            view.downcast_ref::<NSButton>().is_some_and(matches)
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
    }

    fn shown(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
        NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|window| window.isVisible())
            .collect()
    }

    fn close_all(mtm: MainThreadMarker) {
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn model() -> PreferencesModel {
        let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
        model.outputs = vec!["DP-1".to_owned()];
        model.workspace_layout_rows = vec![WorkspaceLayoutRow {
            workspace: 0,
            name: "1".to_owned(),
            layout: LayoutId::Tall,
        }];
        model.floating.applications = vec![tessera_settings::FloatingBundle {
            bundle_id: APP.to_owned(),
            window_titles: Vec::new(),
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }];
        model.floating.float_small_windows = true;
        model.floating.small_window_threshold = LIMIT;
        model
    }

    /// The small-window limit of the model, in its box on the Rules page.
    const LIMIT: u32 = 321;

    /// The adapter of the application: one rule, one open window of the same application.
    fn adapter() -> AppKitRuntimeAdapter {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| {
                OpenWindows::Listed(vec![OpenWindowRow {
                    app_name: None,
                    size: None,
                    app: APP.to_owned(),
                    instance: APP.to_owned(),
                    title: Some("Rule window".to_owned()),
                    placement: Some(WindowPlacement::new(
                        tessera_core::layout::WindowId::new(1),
                        0,
                    )),
                    workspace: Some(0),
                    identity: Default::default(),
                }])
            }),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter
    }

    /// Presses `button` of the page and returns the editor window titled `title`, invisible.
    fn press_and_find_editor(
        mtm: MainThreadMarker,
        button: &NSButton,
        title: &str,
    ) -> Retained<NSWindow> {
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin_pooled();
        let sheet = shown(mtm)
            .into_iter()
            .find(|shown| shown.title().to_string() == title)
            .unwrap_or_else(|| {
                panic!(
                    "the editor \"{title}\" is not on screen: {:?}",
                    shown(mtm)
                        .iter()
                        .map(|w| w.title().to_string())
                        .collect::<Vec<_>>()
                )
            });
        sheet.setAlphaValue(0.0);
        sheet.setIgnoresMouseEvents(true);
        sheet
    }

    fn assert_sheet_of(sheet: &NSWindow, window: &NSWindow, how: &str) {
        let parent = sheet.sheetParent();
        assert!(
            parent
                .as_deref()
                .is_some_and(|parent| std::ptr::eq(parent, window)),
            "{how}: the editor is a sheet of the Preferences window, not a window of its own \
             (sheet parent: {:?})",
            parent.map(|parent| parent.title().to_string())
        );
        assert!(
            window
                .attachedSheet()
                .is_some_and(|attached| std::ptr::eq(&*attached, sheet)),
            "{how}: the Preferences window shows the editor as its attached sheet"
        );
    }

    /// "New rule" on the Rules page, with another window holding the keyboard.
    fn a_new_rule_hangs_from_the_preferences_window(mtm: MainThreadMarker) {
        let adapter = adapter();
        let localizer = Localizer::with_locale("en");
        let window = present_invisibly(&adapter, mtm, SectionId::Rules);
        let other = other_key_window(mtm);
        assert!(
            !window.isKeyWindow(),
            "the Preferences window must not be key for this test"
        );
        let name = localizer.text("ui-rules-new");
        let content = window.contentView().expect("the window has content");
        let button = button_where(&content, &|button| button.title().to_string() == name)
            .unwrap_or_else(|| panic!("the Rules page offers no \"{name}\""));
        let sheet = press_and_find_editor(mtm, &button, &localizer.text("ui-rules-dialog-new"));
        assert_sheet_of(&sheet, &window, "from the Rules page");
        other.close();
        close_all(mtm);
    }

    /// "Create rule" on the Areas and windows page: the page of the rules is not the one on
    /// screen, and the editor still hangs from the Preferences window.
    fn a_rule_drafted_from_the_areas_page_hangs_from_the_preferences_window(mtm: MainThreadMarker) {
        let adapter = adapter();
        let localizer = Localizer::with_locale("en");
        let window = present_invisibly(&adapter, mtm, SectionId::Session);
        let other = other_key_window(mtm);
        assert!(
            !window.isKeyWindow(),
            "the Preferences window must not be key for this test"
        );
        // The Areas page names the entry for the window it belongs to ("Create rule for …",
        // `ui-areas-create-rule-for`), so the lookup matches the name it starts with.
        let name = localizer.text_with(
            "ui-areas-create-rule-for",
            &tessera_i18n::FluentArgs::from_iter([("app", "")]),
        );
        let content = window.contentView().expect("the window has content");
        let button = button_where(&content, &|button| {
            let titled = button.title().to_string();
            button.accessibilityLabel().map_or_else(
                || titled.starts_with(name.trim_end()),
                |label| {
                    label.to_string().starts_with(name.trim_end())
                        || titled.starts_with(name.trim_end())
                },
            )
        })
        .unwrap_or_else(|| panic!("the Areas page offers no \"{name}\""));
        let sheet = press_and_find_editor(mtm, &button, &localizer.text("ui-rules-dialog-new"));
        assert_sheet_of(&sheet, &window, "from the Areas page");
        // Closing it ends the sheet; the window stays.
        let cancel = localizer.text("ui-rule-editor-cancel");
        let content = sheet.contentView().expect("the editor has content");
        let button = button_where(&content, &|button| button.title().to_string() == cancel)
            .unwrap_or_else(|| panic!("the editor offers no \"{cancel}\""));
        // SAFETY: a button of the editor, on the main thread; its action is the editor's own.
        autoreleasepool(|_| unsafe { button.performClick(None) });
        spin_pooled();
        assert!(
            window.attachedSheet().is_none(),
            "Cancel ends the sheet of the Preferences window"
        );
        other.close();
        close_all(mtm);
    }

    /// A limit out of its bounds stays typed in the box; Escape drops it and the box shows the
    /// confirmed limit again.
    fn escape_drops_a_limit_the_page_did_not_take(mtm: MainThreadMarker) {
        let adapter = adapter();
        let window = present(&adapter, mtm, SectionId::Rules);
        let content = window.contentView().expect("the window has content");
        let limit = |view: &NSView| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field.isEditable() && field.stringValue().to_string() == LIMIT.to_string()
            })
        };
        // The core declares the limit box only: the number peer is the box alone, no knob.
        let row = find_view(&content, &|view| view.subviews().iter().any(|v| limit(&v)))
            .expect("the Rules page shows the small-window limit in a box");
        assert!(
            !row.subviews()
                .iter()
                .any(|v| v.downcast_ref::<NSSlider>().is_some()),
            "the small-window limit shows no knob beside its box"
        );
        let field = row
            .subviews()
            .iter()
            .find(|view| limit(view))
            .and_then(|view| view.downcast::<NSTextField>().ok())
            .expect("the box of the limit");
        field.setStringValue(&NSString::from_str("abc"));
        // SAFETY: the box's own action and target, on the main thread, as Return sends them.
        autoreleasepool(|_| unsafe {
            field.sendAction_to(field.action(), field.target().as_deref())
        });
        spin_pooled();
        assert_eq!(
            field.stringValue().to_string(),
            "abc",
            "a limit the page did not take stays in the box"
        );
        let delegate = field
            .delegate()
            .expect("Escape in the box reaches the page");
        // SAFETY: the delegate method AppKit sends for a key command of the box's editor; the
        // page reads only the selector.
        let took: Bool = autoreleasepool(|_| unsafe {
            msg_send![&*delegate, control: &*field, textView: &*field, doCommandBySelector: sel!(cancelOperation:)]
        });
        spin_pooled();
        assert!(
            took.as_bool(),
            "the page takes Escape while the box holds a draft"
        );
        assert_eq!(
            field.stringValue().to_string(),
            LIMIT.to_string(),
            "Escape brings the confirmed limit back"
        );
        close_all(mtm);
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "a_new_rule_hangs_from_the_preferences_window",
                Box::new(move || a_new_rule_hangs_from_the_preferences_window(mtm)),
            ),
            (
                "a_rule_drafted_from_the_areas_page_hangs_from_the_preferences_window",
                Box::new(move || {
                    a_rule_drafted_from_the_areas_page_hangs_from_the_preferences_window(mtm)
                }),
            ),
            (
                "escape_drops_a_limit_the_page_did_not_take",
                Box::new(move || escape_drops_a_limit_the_page_did_not_take(mtm)),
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
