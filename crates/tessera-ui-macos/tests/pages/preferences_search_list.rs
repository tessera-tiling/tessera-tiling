// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of search hits is built by the first query, hangs under the preferences window, says
//! how many hits it shows when it leaves some out, and answers the keys of the search box: the
//! down arrow, Escape and Return.
//!
//! The window is transparent and takes no click, and its list follows it. The case takes no key
//! window: where the system gives buttons the keyboard (Full Keyboard Access), the down arrow
//! would hand the keys to the list, so that step is left out and said.
//!
//! `harness = false`: the views only exist on the process main thread.

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{close_all, find_view, present_invisibly, spin_pooled};
    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{Bool, Sel};
    use objc2::{MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSButton, NSStackView, NSTextField, NSWindow};
    use objc2_foundation::{NSNotification, NSString};
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::{NavigationSearch, SectionId, build_search_index};
    use tessera_ui::preferences::pages::shell::search_status;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn lists(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
        NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|window| window.class().name().to_bytes() == b"TesseraSearchResults")
            .collect()
    }

    fn shown(mtm: MainThreadMarker) -> bool {
        lists(mtm).iter().any(|list| list.isVisible())
    }

    fn type_in(field: &NSTextField, text: &str) {
        let delegate = field.delegate().expect("the box reports its edits");
        field.setStringValue(&NSString::from_str(text));
        // SAFETY: the notification AppKit posts for an edit of this box, on the main thread.
        autoreleasepool(|_| unsafe {
            let note = NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(field),
            );
            let _: () = msg_send![&*delegate, controlTextDidChange: &*note];
        });
        spin_pooled();
    }

    fn command(field: &NSTextField, selector: Sel) -> bool {
        let delegate = field.delegate().expect("the box answers its keys");
        // SAFETY: the delegate method AppKit sends for a key command of the box's editor; the
        // delegate reads only the selector.
        let took: Bool = autoreleasepool(|_| unsafe {
            msg_send![&*delegate, control: field, textView: field, doCommandBySelector: selector]
        });
        spin_pooled();
        took.as_bool()
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let localizer = Localizer::with_locale("en");
        let adapter = AppKitRuntimeAdapter::new();
        let model = || PreferencesModel::new(&Localizer::with_locale("en"));
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = present_invisibly(&adapter, mtm, SectionId::Session);
        let placeholder = localizer.text("ui-nav-search-placeholder");
        let content = window.contentView().expect("the window has content");
        let field = find_view(&content, &|view| {
            view.downcast_ref::<NSTextField>().is_some_and(|field| {
                field
                    .placeholderString()
                    .is_some_and(|text| text.to_string() == placeholder)
            })
        })
        .and_then(|view| view.downcast::<NSTextField>().ok())
        .expect("the sidebar has a search box");
        assert!(lists(mtm).is_empty(), "no list before the first query");

        // The line of the core stands under a list that leaves hits out, and under no other.
        let index = build_search_index(&localizer).offered(&model());
        for (query, leaves_out) in [("window", true), ("top screen padding", false)] {
            type_in(&field, query);
            let mut typed = NavigationSearch::default();
            typed.set_query(query);
            let said = search_status(&typed, &index, &localizer).expect("a query has a status");
            assert_eq!(said.under_answers, leaves_out, "{query}");
            let list = lists(mtm).pop().expect("the first query builds the list");
            let content = list.contentView().expect("the list has content");
            // The live line of the core stands beside the drawn column, in a view of no size.
            let column = find_view(&content, &|view| {
                view.downcast_ref::<NSStackView>().is_some()
            })
            .expect("the list has a column");
            let line = find_view(&column, &|view| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|line| line.stringValue().to_string() == said.text)
            });
            assert_eq!(line.is_some(), leaves_out, "{query}");
        }

        // A word the English index holds; without a hit Return has nothing to open.
        let query = "layout";
        type_in(&field, query);
        let list = lists(mtm).pop().expect("the first query builds the list");
        assert!(list.isVisible(), "the list is on show");
        let content = list.contentView().expect("the list has content");
        assert!(
            find_view(&content, &|view| view.downcast_ref::<NSButton>().is_some()).is_some(),
            "the query has a hit"
        );
        assert_eq!(list.alphaValue(), 0.0, "the list follows its unseen window");
        assert!(
            list.parentWindow()
                .is_some_and(|parent| parent.windowNumber() == window.windowNumber()),
            "the list hangs under the preferences window"
        );

        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: a plain getter of `NSApplication`.
        let full: Bool = unsafe { msg_send![&*app, isFullKeyboardAccessEnabled] };
        if full.as_bool() {
            println!("UNRUN step: the down arrow gives the list the keys here");
        } else {
            assert!(command(&field, sel!(moveDown:)), "the box takes the arrow");
            assert!(shown(mtm), "the arrow keeps the list");
            assert!(!list.isKeyWindow(), "the keys stay with the box");
        }

        assert!(command(&field, sel!(cancelOperation:)), "Escape is taken");
        assert!(!shown(mtm), "Escape takes the list away");

        type_in(&field, "");
        type_in(&field, query);
        assert_eq!(lists(mtm).len(), 1, "one list serves every query");
        assert!(shown(mtm), "the list comes back");
        assert!(command(&field, sel!(insertNewline:)), "Return is taken");
        assert!(
            !shown(mtm),
            "Return opens the first hit and leaves the list"
        );
        close_all(mtm);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
