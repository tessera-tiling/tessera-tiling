// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas and windows page that is already open follows a monitor that changed its size:
//! when the session reports the change, the card of that monitor shows the new size.
//!
//! The page is a view that only exists on the process main thread, so the test has
//! `harness = false`; it needs a macOS session.

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::rc::Rc;

    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSTextField, NSView};
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost, SESSION_CHANGED_ACTION};
    use tessera_ui_macos::AppKitRuntimeAdapter;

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
        model.monitors = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
        model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
        model.focused_output = Some(1);
        // One card per monitor.
        model
            .general
            .unavailable
            .insert("workspaces.assignments".to_owned(), "monitors".to_owned());
        // The model the session holds: the size of a monitor changes under the page.
        let model = Rc::new(RefCell::new(model));
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let snapshot = Rc::new({
            let model = Rc::clone(&model);
            move || model.borrow().clone()
        });
        adapter.configure_preferences(
            snapshot(),
            snapshot,
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Session);
        let page = window.contentView().expect("the window has content");
        let before = texts(&page);
        assert!(
            before.iter().any(|text| text.contains("1080 × 1920")),
            "the card shows the size it opened with: {before:?}"
        );

        model.borrow_mut().monitor_sizes.insert(2, (900, 1600));
        adapter.activate_action(SESSION_CHANGED_ACTION);

        let page = window.contentView().expect("the window has content");
        let after = texts(&page);
        assert!(
            after.iter().any(|text| text.contains("900 × 1600")),
            "the card shows the size the monitor has now: {after:?}"
        );
        assert!(
            !after.iter().any(|text| text.contains("1080 × 1920")),
            "no card keeps the old size: {after:?}"
        );
        println!("test areas_resolution_refresh ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
