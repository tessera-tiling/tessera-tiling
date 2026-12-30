// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar search of the new pages: the empty result says where to look, Return opens the first hit and Escape clears, and every hit of a page names a drawn control.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread, which
//! libtest never gives a test. The window is opened through the application's own preferences
//! action, then made fully transparent and click-through before the run loop can draw it, so
//! it never shows in the logged-in session; it is closed at the end. Needs a macOS session with
//! a window server. Each case builds its own session; a name on the command line runs only the
//! cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use std::rc::Rc;

    use crate::common;
    use crate::new_pages::*;
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, Sel};
    use objc2::{MainThreadMarker, msg_send, sel};
    use objc2_app_kit::{NSBox, NSColorSpace, NSTextField, NSWindow};
    use objc2_foundation::{NSNotification, NSString};

    use tessera_ui::preferences::navigation::{NavigationSearch, SectionId};

    use tessera_i18n::Localizer;
    use tessera_ui_macos::preferences::pages;

    /// The search box of the window; it lives in the sidebar, above the list of pages.
    fn search_of(window: &NSWindow, localizer: &Localizer) -> Retained<NSTextField> {
        let placeholder = localizer.text("ui-nav-search-placeholder");
        let content = window.contentView().expect("the window has content");
        find(&content, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| text_of(field.placeholderString()) == placeholder)
        })
        .and_then(|view| view.downcast::<NSTextField>().ok())
        .expect("the window has its search")
    }

    /// Types `query` in the window's search, as a reader does.
    fn type_query(window: &NSWindow, localizer: &Localizer, query: &str) {
        let field = search_of(window, localizer);
        field.setStringValue(&NSString::from_str(query));
        let delegate = field.delegate().expect("the search has a delegate");
        // SAFETY: the notification names the field it comes from; the delegate of the search
        // answers `controlTextDidChange:` with it, as AppKit sends it after a keystroke.
        let _: () = unsafe {
            let edit = NSNotification::notificationWithName_object(
                &NSString::from_str("NSControlTextDidChangeNotification"),
                Some(&field),
            );
            msg_send![&*delegate, controlTextDidChange: &*edit]
        };
    }

    /// Sends `command` (`insertNewline:`, `moveDown:`, `cancelOperation:`) to the search as its
    /// text editor does; whether the search took it.
    fn press_in_search(window: &NSWindow, localizer: &Localizer, command: Sel) -> bool {
        let field = search_of(window, localizer);
        let delegate = field.delegate().expect("the search has a delegate");
        // SAFETY: the delegate answers `control:textView:doCommandBySelector:`; the field
        // stands for the text editor, which the answer does not read.
        let handled: Bool = unsafe {
            msg_send![&*delegate, control: &*field, textView: &*field, doCommandBySelector: command]
        };
        handled.as_bool()
    }

    /// The texts of the hit list hung under the search: its labels and notices.
    fn hit_texts(window: &NSWindow) -> Vec<String> {
        let mut texts = Vec::new();
        for child in window.childWindows().iter().flat_map(|all| all.iter()) {
            let Some(content) = child.contentView() else {
                continue;
            };
            let mut fields: Vec<Retained<NSTextField>> = Vec::new();
            common::collect(&content, &mut fields);
            texts.extend(fields.iter().map(|text| text.stringValue().to_string()));
        }
        texts
    }

    /// Nothing found says so and where to look, in the list under the search.
    fn an_empty_search_says_where_to_look(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Mouse);
        type_query(&window, &adapter.localizer(), "zzzz");
        let localizer = adapter.localizer();
        let said = format!(
            "{} {}",
            localizer.text("ui-nav-search-no-results"),
            localizer.text("ui-nav-search-no-results-hint")
        );
        assert!(
            hit_texts(&window).contains(&said),
            "the list says \"{said}\", has {:?}",
            hit_texts(&window)
        );
        type_query(&window, &adapter.localizer(), "");
        assert!(
            hit_texts(&window).is_empty(),
            "an empty query hides the list"
        );
        window.close();
    }

    /// Return opens the first hit and Escape empties the box (with the list).
    fn enter_opens_the_first_hit_and_escape_clears(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Mouse);
        type_query(&window, &adapter.localizer(), "layout");
        assert!(!hit_texts(&window).is_empty(), "\"layout\" lists hits");
        assert!(press_in_search(
            &window,
            &adapter.localizer(),
            sel!(insertNewline:)
        ));
        assert!(
            hit_texts(&window).is_empty(),
            "opening a hit closes the list"
        );
        type_query(&window, &adapter.localizer(), "layout");
        assert!(press_in_search(
            &window,
            &adapter.localizer(),
            sel!(cancelOperation:)
        ));
        assert_eq!(
            search_of(&window, &adapter.localizer())
                .stringValue()
                .to_string(),
            ""
        );
        assert!(hit_texts(&window).is_empty(), "Escape closes the list");
        assert!(
            press_in_search(&window, &adapter.localizer(), sel!(cancelOperation:)),
            "the library takes the Escape it answers by closing"
        );
        assert!(
            !window.isVisible(),
            "Escape on an empty box closes the window"
        );
        window.close();
    }

    /// A page shows only the controls its body draws, so every hit the search offers on that
    /// page names one of them (`Extras::anchors`, by anchor or by the control id the window also
    /// focuses), whatever the session: areas movable or not, no or two monitors, MCP on or off.
    fn every_hit_of_a_page_names_a_drawn_control(session: &Session) {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let localizer = Rc::new(session.localizer());
        let mut dangling = Vec::new();
        // The switch of the header belongs to the shell: the title bar draws it, no page does.
        let shell = tessera_ui::preferences::pages::shell::shell(
            |_| true,
            SectionId::Application,
            Some(true),
        );
        for (areas_move, monitors, mcp) in [true, false]
            .into_iter()
            .flat_map(|areas| [0, 2].map(|monitors| (areas, monitors)))
            .flat_map(|(areas, monitors)| [true, false].map(|mcp| (areas, monitors, mcp)))
        {
            let mut model = model(&State::new());
            if !areas_move {
                model
                    .general
                    .unavailable
                    .insert("workspaces.assignments".into(), "Cannot move".into());
            }
            model.monitor_move_targets = [(1, "Monitor 1"), (2, "Monitor 2")][..monitors]
                .iter()
                .map(|(id, name)| (*id, (*name).to_owned()))
                .collect();
            model.general.mcp_enabled = mcp;
            let index = pages::search_index(&localizer, &model);
            for section in SectionId::all().iter().copied() {
                let mut page = tessera_ui_macos::page_for_test(model.clone(), section, false, mtm);
                let drawn = page.anchors();
                for entry in index.entries_for(section) {
                    // A control inside a closed fold is drawn once the search opens the fold.
                    if shell.node_of_anchor(&entry.anchor).is_none()
                        && !drawn.contains(&entry.anchor)
                        && !page.reveal(&entry.anchor)
                    {
                        dangling.push(format!(
                            "{} (areas move {areas_move}, {monitors} monitors, MCP {mcp})",
                            entry.anchor
                        ));
                    }
                }
            }
        }
        assert!(
            dangling.is_empty(),
            "search hits on a page with no drawn control:\n{}",
            dangling.join("\n")
        );
    }

    /// The shortcut hint inside the search box shows exactly when the core says it does
    /// (`NavigationSearch::hint_visible`), for every query a reader types.
    fn the_key_hint_follows_the_core(adapter: &Session) {
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Mouse);
        let localizer = adapter.localizer();
        // The hint is inside the bordered keycap beside the editable search field.
        let hint_shown = |window: &NSWindow| {
            let field = search_of(window, &localizer);
            // SAFETY: the field is alive and on the main thread.
            let box_ = unsafe { field.superview() }.expect("the search has a box");
            box_.subviews()
                .iter()
                .find_map(|view| view.downcast_ref::<NSBox>().map(|badge| !badge.isHidden()))
                .expect("the box draws the hint")
        };
        let cap = search_of(&window, &localizer);
        // SAFETY: the superview is read on the main thread, which owns the views.
        let field = unsafe { cap.superview() }.expect("the search sits in its box");
        let fill = field
            .subviews()
            .iter()
            .find_map(|view| view.downcast_ref::<NSBox>().map(NSBox::fillColor))
            .and_then(|fill| fill.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
            .expect("the key cap has a fill");
        assert!(fill.alphaComponent() > 0.0, "the key cap is filled");
        let mut core = NavigationSearch::default();
        assert_eq!(
            hint_shown(&window),
            core.hint_visible(),
            "before any typing"
        );
        for query in ["layout", "", "  ", "zzzz", ""] {
            type_query(&window, &localizer, query);
            core.set_query(query);
            assert_eq!(
                hint_shown(&window),
                core.hint_visible(),
                "the hint after typing {query:?}"
            );
        }
        window.close();
    }

    fn search_result_section_contrasts_with_popup(adapter: &Session) {
        use block2::StackBlock;
        use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
        use tessera_ui::wcag::{composite, contrast_ratio};

        adapter.switch_to("en");
        let window = present(adapter, SectionId::Mouse);
        type_query(&window, &adapter.localizer(), "layout");
        let popup = window
            .childWindows()
            .expect("search popup")
            .firstObject()
            .expect("popup");
        let content = popup.contentView().expect("popup content");
        let card = content.downcast_ref::<NSBox>().expect("popup card");
        let mut fields: Vec<Retained<NSTextField>> = Vec::new();
        common::collect(&content, &mut fields);
        let section = SectionId::Layouts.title(&adapter.localizer());
        let label = fields
            .iter()
            .find(|field| field.stringValue().to_string() == section)
            .expect("section label");
        // SAFETY: these AppKit appearance names are process-lifetime constants.
        for name in unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] } {
            let appearance = NSAppearance::appearanceNamed(name).expect("appearance");
            appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                let srgb = NSColorSpace::sRGBColorSpace();
                let ground = card
                    .fillColor()
                    .colorUsingColorSpace(&srgb)
                    .expect("card sRGB");
                let ink = label
                    .textColor()
                    .expect("section ink")
                    .colorUsingColorSpace(&srgb)
                    .expect("ink sRGB");
                let rgb = |color: &objc2_app_kit::NSColor| {
                    [
                        color.redComponent(),
                        color.greenComponent(),
                        color.blueComponent(),
                    ]
                    .map(|v| (v * 255.0).round() as u8)
                };
                let ground = rgb(&ground);
                let ink = composite(rgb(&ink), ground, ink.alphaComponent());
                let ratio = contrast_ratio(ink.map(f64::from), ground.map(f64::from));
                assert!(ratio >= 4.5, "{name:?}: {ratio}");
            }));
        }
        window.close();
    }

    pub fn main() {
        let cases: [Case; 5] = [
            (
                "search_result_section_contrasts_with_popup",
                search_result_section_contrasts_with_popup,
            ),
            (
                "the_key_hint_follows_the_core",
                the_key_hint_follows_the_core,
            ),
            (
                "an_empty_search_says_where_to_look",
                an_empty_search_says_where_to_look,
            ),
            (
                "enter_opens_the_first_hit_and_escape_clears",
                enter_opens_the_first_hit_and_escape_clears,
            ),
            (
                "every_hit_of_a_page_names_a_drawn_control",
                every_hit_of_a_page_names_a_drawn_control,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
