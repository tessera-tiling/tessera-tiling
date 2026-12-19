// SPDX-License-Identifier: GPL-3.0-or-later
//! A Areas and windows page whose session did not change is not touched when the session
//! is read again: the poll runs every second, so any view it replaces keeps the layout engine
//! busy while the window sits idle.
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

    /// The address of every view under `view`, in tree order.
    fn identities(view: &NSView) -> Vec<usize> {
        let mut found = Vec::new();
        let mut stack = vec![view.retain()];
        while let Some(view) = stack.pop() {
            found.push(&*view as *const NSView as usize);
            stack.extend(view.subviews().iter());
        }
        found
    }

    /// Every text a label under `view` shows.
    fn texts(view: &NSView) -> Vec<String> {
        let mut found = Vec::new();
        let mut stack = vec![view.retain()];
        while let Some(view) = stack.pop() {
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
        *windows.borrow_mut() = vec![placed("Firefox", 1, 0), placed("Mail", 2, 1)];
        adapter.activate_action(SESSION_CHANGED_ACTION);
        crate::common::settle(&window);

        let settled = identities(&page);
        for _ in 0..5 {
            adapter.activate_action(SESSION_CHANGED_ACTION);
        }
        assert_eq!(
            identities(&page),
            settled,
            "reading an unchanged session replaced views of the open page"
        );

        // A window that only retitles itself (a terminal's spinner, a browser tab) is read in
        // place: the labels change, no view is replaced.
        windows.borrow_mut()[0].title = Some("Firefox retitled".to_owned());
        adapter.activate_action(SESSION_CHANGED_ACTION);
        assert_eq!(
            identities(&page),
            settled,
            "a retitled window replaced views of the open page"
        );
        let shown = texts(&page);
        assert!(
            shown.iter().any(|text| text.contains("Firefox retitled")),
            "the row shows the new title: {shown:?}"
        );
        assert!(
            !shown.iter().any(|text| text.contains("Firefox window")),
            "the row no longer shows the old title: {shown:?}"
        );
        window.close();
        println!("test prefs_idle_layout ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
