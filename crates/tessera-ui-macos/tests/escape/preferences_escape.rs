// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape in a text box of a preferences page is the core's to decide: the library sends the one
//! neutral event and realizes the answer. A draft or a search text is dropped and the window
//! stays; with nothing to drop the page answers `Pass` and the library closes the window.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! They are made transparent and click-through before the run loop can draw them and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{close_all, find_view, present_invisibly, run_case, spin_pooled, unfold};
    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{MainThreadMarker, Message, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSTextField, NSView};
    use objc2_foundation::{NSNotification, NSString};
    use tessera_i18n::Localizer;
    use tessera_settings::NotificationStyle;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The small-window limit of the model, in its box on the Rules page.
    const LIMIT: u32 = 321;
    /// The title of the row of the minimum window width, on the Layouts page.
    const MIN_WIDTH: &str = "ui-label-window-minimum-width";
    /// How long a notice stays, in its box on the Application page.
    const DURATION: u32 = 4321;

    /// How a test finds the number box of a page.
    #[derive(Clone, Copy)]
    enum Which {
        /// The editable box that shows this number.
        Value(u32),
        /// The editable box in the row whose title is this catalog entry.
        Row(&'static str),
        /// The search box of the page.
        Search,
    }

    /// The search box of the page on show: the visible editable box that reports each edit (the
    /// number boxes of the other pages report on commit; the window's own search is the one
    /// the sidebar names).
    fn find_search(content: &NSView) -> Option<Retained<NSTextField>> {
        let sidebar = Localizer::with_locale("en").text("ui-nav-search-placeholder");
        find_view(content, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field.isEditable()
                    && !field.isHiddenOrHasHiddenAncestor()
                    && field
                        .placeholderString()
                        .is_none_or(|text| text.to_string() != sidebar)
                    && field.delegate().is_some_and(|delegate| {
                        AsRef::<AnyObject>::as_ref(&*delegate)
                            .class()
                            .name()
                            .to_bytes()
                            == b"TesseraPrefsFieldDelegate"
                    })
            })
        })
        .and_then(|view| view.downcast::<NSTextField>().ok())
    }

    /// The first editable text box under `view`.
    fn editable_under(view: &NSView) -> Option<Retained<NSTextField>> {
        if let Some(field) = view.downcast_ref::<NSTextField>()
            && field.isEditable()
        {
            return Some(field.retain());
        }
        view.subviews()
            .iter()
            .find_map(|inner| editable_under(&inner))
    }

    fn model() -> PreferencesModel {
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        model.floating.float_small_windows = true;
        model.floating.small_window_threshold = LIMIT;
        model.general.notification_style = NotificationStyle::Hud;
        model.general.hud.duration_ms = DURATION;
        model
    }

    /// The page of `section` open in an invisible window, and its number box that shows `value`.
    fn page(
        mtm: MainThreadMarker,
        section: SectionId,
        which: Which,
    ) -> (AppKitRuntimeAdapter, Retained<NSTextField>) {
        let adapter = AppKitRuntimeAdapter::new();
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = present_invisibly(&adapter, mtm, section);
        // The rows of a group start inside a closed fold, which draws no row.
        if matches!(which, Which::Row(_)) {
            unfold(&window);
        }
        let content = window.contentView().expect("the window has content");
        let field = match which {
            Which::Value(value) => find_view(&content, &|view| {
                view.downcast_ref::<NSTextField>().is_some_and(|field| {
                    field.isEditable() && field.stringValue().to_string() == value.to_string()
                })
            })
            .and_then(|view| view.downcast::<NSTextField>().ok()),
            Which::Row(id) => {
                let title = Localizer::with_locale("en").text(id);
                let mut row = find_view(&content, &|view| {
                    view.downcast_ref::<NSTextField>()
                        .is_some_and(|label| label.stringValue().to_string() == title)
                });
                // The row is the nearest view above the title that holds a box.
                let mut found = None;
                while let Some(view) = row {
                    found = editable_under(&view);
                    if found.is_some() {
                        break;
                    }
                    // SAFETY: `superview` only reads the view's parent, on the main thread.
                    row = unsafe { view.superview() };
                }
                found
            }
            Which::Search => find_search(&content),
        }
        .unwrap_or_else(|| panic!("the {section:?} page shows no box for the number"));
        (adapter, field)
    }

    /// Sends Escape to the box as AppKit does and tells whether the page took it.
    fn escape(field: &NSTextField) -> bool {
        let delegate = field
            .delegate()
            .expect("Escape in the box reaches the page");
        // SAFETY: the delegate method AppKit sends for a key command of the box's editor; the
        // page reads only the selector.
        let took: Bool = autoreleasepool(|_| unsafe {
            msg_send![&*delegate, control: field, textView: field, doCommandBySelector: sel!(cancelOperation:)]
        });
        spin_pooled();
        took.as_bool()
    }

    /// A draft is dropped: the box shows the confirmed number again and the window stays.
    fn draft_is_dropped(mtm: MainThreadMarker, section: SectionId, which: Which) {
        let (_adapter, field) = page(mtm, section, which);
        let window = field.window().expect("the box is in the window");
        let confirmed = field.stringValue().to_string();
        field.setStringValue(&NSString::from_str("abc"));
        // SAFETY: the box's own action and target, on the main thread, as Return sends them.
        autoreleasepool(|_| unsafe {
            field.sendAction_to(field.action(), field.target().as_deref())
        });
        spin_pooled();
        assert_eq!(field.stringValue().to_string(), "abc", "the draft stays");
        assert!(
            escape(&field),
            "the page takes Escape while the box holds a draft"
        );
        assert_eq!(
            field.stringValue().to_string(),
            confirmed,
            "Escape brings the confirmed number back"
        );
        assert!(window.isVisible(), "dropping a draft keeps the window");
        close_all(mtm);
    }

    /// With no draft the page answers `Pass` and the window closes.
    fn nothing_to_drop_closes_the_window(mtm: MainThreadMarker, section: SectionId, which: Which) {
        let (_adapter, field) = page(mtm, section, which);
        let window = field.window().expect("the box is in the window");
        assert!(
            escape(&field),
            "the library takes the Escape it answers by closing"
        );
        assert!(
            !window.isVisible(),
            "Escape with nothing to drop closes the window"
        );
        close_all(mtm);
    }

    /// The search of the page holds a text: Escape empties it and the window stays; the next
    /// Escape finds nothing to drop and closes the window.
    fn search_is_emptied_then_window_closes(mtm: MainThreadMarker, section: SectionId) {
        let (_adapter, field) = page(mtm, section, Which::Search);
        let window = field.window().expect("the box is in the window");
        field.setStringValue(&NSString::from_str("abc"));
        let delegate = field.delegate().expect("the search reports what it reads");
        // SAFETY: the box is the object of its own text-change notification, as AppKit posts it.
        let changed = unsafe {
            NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(&field),
            )
        };
        // SAFETY: the delegate method AppKit sends after each edit of the box's text.
        autoreleasepool(|_| unsafe {
            let _: () = msg_send![&*delegate, controlTextDidChange: &*changed];
        });
        spin_pooled();
        // The page draws the tree again: the box in the window is the one that shows the text.
        let content = window.contentView().expect("the window has content");
        let field = find_search(&content).expect("the search is still on the page");
        assert_eq!(field.stringValue().to_string(), "abc", "the text stays");
        assert!(
            escape(&field),
            "the page takes Escape while it holds a search"
        );
        let field = find_search(&content).expect("the search is still on the page");
        assert_eq!(
            field.stringValue().to_string(),
            "",
            "Escape empties the search"
        );
        assert!(window.isVisible(), "emptying the search keeps the window");
        assert!(
            escape(&field),
            "the library takes the Escape it answers by closing"
        );
        assert!(
            !window.isVisible(),
            "Escape with no search closes the window"
        );
        close_all(mtm);
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let mut tests: Vec<Case> = [
            ("rules", SectionId::Rules, Which::Value(LIMIT)),
            ("layouts", SectionId::Layouts, Which::Row(MIN_WIDTH)),
            ("settings", SectionId::Application, Which::Value(DURATION)),
        ]
        .into_iter()
        .flat_map(|(name, section, which)| {
            let drop: Case = (
                Box::leak(
                    format!("{name}_escape_drops_a_draft_and_keeps_the_window").into_boxed_str(),
                ),
                Box::new(move || draft_is_dropped(mtm, section, which)),
            );
            let close: Case = (
                Box::leak(
                    format!("{name}_escape_with_no_draft_closes_the_window").into_boxed_str(),
                ),
                Box::new(move || nothing_to_drop_closes_the_window(mtm, section, which)),
            );
            [drop, close]
        })
        .collect();
        for (name, section) in [
            (
                "areas_search_escape_empties_it_then_closes",
                SectionId::Session,
            ),
            (
                "shortcuts_search_escape_empties_it_then_closes",
                SectionId::Shortcuts,
            ),
        ] {
            tests.push((
                name,
                Box::new(move || search_is_emptied_then_window_closes(mtm, section)),
            ));
        }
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
