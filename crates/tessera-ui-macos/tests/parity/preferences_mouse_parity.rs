// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page: an option's title is medium weight, and the "Edit in Shortcuts" link has no
//! bezel. The diagrams' teal is `mouse_diagram_color`.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it, and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::run_case;
    use crate::common::settle;
    use crate::common::spin;
    use std::rc::Rc;
    use std::time::Duration;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSButton, NSView, NSWindow};
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui::{PreferencesHost, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    /// The preferences window open on the Mouse page in English, invisible.
    fn present(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) -> Retained<NSWindow> {
        adapter.once_after(Duration::ZERO, Box::new(|| {}));
        spin();
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Mouse);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(
            minimum.width,
            f64::from(WindowSpec::PREFERENCES.height()).max(minimum.height),
        ));
        settle(&window);
        window
    }

    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find(view, matches)
    }

    /// The four option titles are medium, neither regular nor bold.
    fn the_option_titles_are_medium_weight(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) {
        let window = present(adapter, mtm);
        crate::common::assert_medium(
            &window,
            &Localizer::with_locale("en"),
            &[
                "ui-label-mouse-follows-focus",
                "ui-label-focus-follows-mouse",
                "ui-label-mouse-swaps-windows",
                "ui-label-mouse-resizes-windows",
            ],
        );
        window.close();
    }

    /// The header row's "Edit in Shortcuts" is a plain text link with the chevron, no bezel.
    fn the_edit_in_shortcuts_link_has_no_bezel(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
    ) {
        let window = present(adapter, mtm);
        let content = window.contentView().expect("the window has content");
        let title = Localizer::with_locale("en").text("ui-mouse-shortcuts-link");
        let link = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        })
        .unwrap_or_else(|| panic!("the Mouse page has no \"{title}\" button"));
        let button = link.downcast_ref::<NSButton>().expect("a button");
        assert!(!button.isBordered(), "a text link draws no bezel");
        assert!(button.image().is_some(), "the link carries the chevron");
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let mut failed = Vec::new();
        for (name, run) in [
            (
                "the_option_titles_are_medium_weight",
                the_option_titles_are_medium_weight as fn(&AppKitRuntimeAdapter, MainThreadMarker),
            ),
            (
                "the_edit_in_shortcuts_link_has_no_bezel",
                the_edit_in_shortcuts_link_has_no_bezel,
            ),
        ] {
            if !run_case(mtm, name, || run(&adapter, mtm)) {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
