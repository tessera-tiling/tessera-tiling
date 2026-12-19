// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas and windows page that is already open follows the session: when the session
//! reports a change (`Context::session_changed`, the notification every other page follows),
//! its window list and the counts on its cards read the windows again, with no timer.
//!
//! The page is a view that only exists on the process main thread, so the test has
//! `harness = false`; it needs a macOS session.

#[cfg(target_os = "macos")]
mod native {
    use crate::common::placed;
    use std::cell::RefCell;
    use std::rc::Rc;

    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSTextField, NSView};
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{
        OpenWindowRow, OpenWindows, PreferencesModel, WorkspaceLayoutRow,
    };
    use tessera_ui::{ActionBus, PreferencesHost, SESSION_CHANGED_ACTION};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// Every text a label under `view` shows, the chips' own labels apart: a chip of the filter
    /// repeats the title of the card it names, and a card is counted once.
    fn texts(view: &NSView) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![view.retain()];
        while let Some(view) = stack.pop() {
            if view.class().name().to_bytes() == b"TesseraChipButton" {
                continue;
            }
            if let Some(field) = view.downcast_ref::<NSTextField>() {
                found.push(field.stringValue().to_string());
            }
            stack.extend(view.subviews().iter());
        }
        found
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.workspace_layout_rows = (0..2)
            .map(|workspace| WorkspaceLayoutRow {
                workspace,
                name: format!("Area {}", workspace + 1),
                layout: LayoutId::Tall,
            })
            .collect();
        // The windows the session lists now, and the model it holds: both change under the page.
        let windows: Rc<RefCell<Vec<OpenWindowRow>>> = Rc::default();
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let snapshot = Rc::new(move || model.clone());
        adapter.configure_preferences(
            snapshot(),
            snapshot,
            Rc::new({
                let windows = Rc::clone(&windows);
                move || OpenWindows::Listed(windows.borrow().clone())
            }),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Session);
        let page = window.contentView().expect("the window has content");
        // Opened with the session listing no window yet.
        let before = texts(&page);
        assert!(
            !before.iter().any(|text| text.contains("Firefox")),
            "no window before the session lists one: {before:?}"
        );

        *windows.borrow_mut() = vec![placed("Firefox", 1, 0), placed("Mail", 2, 1)];
        adapter.activate_action(SESSION_CHANGED_ACTION);

        let page = window.contentView().expect("the window has content");
        let after = texts(&page);
        assert!(
            after.iter().any(|text| text.contains("Firefox")),
            "the open page lists the window the session now has: {after:?}"
        );
        // Two windows, one on each area: each card counts one more window than before. A card
        // shows the area's name in its head and how many windows it holds in the caption under
        // it (`ui-areas-count`), as two labels.
        let labels = |texts: &[String], text: &str| texts.iter().filter(|t| *t == text).count();
        for name in ["Area 1", "Area 2"] {
            assert_eq!(
                labels(&before, name),
                1,
                "{name:?} heads its card: {before:?}"
            );
            assert_eq!(
                labels(&after, name),
                1,
                "{name:?} heads its card: {after:?}"
            );
        }
        assert_eq!(
            labels(&before, "0 windows"),
            2,
            "both cards start empty: {before:?}"
        );
        assert_eq!(
            labels(&after, "1 window"),
            2,
            "both cards count a window: {after:?}"
        );
        assert_eq!(
            labels(&after, "0 windows"),
            0,
            "no card stays empty: {after:?}"
        );
        println!("test areas_live_refresh ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
