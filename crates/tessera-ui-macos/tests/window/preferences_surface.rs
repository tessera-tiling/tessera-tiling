// SPDX-License-Identifier: GPL-3.0-or-later
//! The surfaces every preferences page shares: the card is a different, lighter fill than the
//! page in both themes and the title bar is the page's own color with no separator, the
//! description of a page is the first line of the document that scrolls, the switches of the
//! rows are the small ones and the symbol of "Copy" is kept off its title.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is opened through the application's preferences action, made transparent and
//! click-through before the run loop can draw it, and closed at the end (its pixels are read
//! from a bitmap of the view, not from the screen). Needs a macOS session with a window
//! server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::run_case;
    use crate::common::settle;
    use crate::common::spin;
    use std::rc::Rc;
    use std::time::Duration;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSApplication, NSApplicationActivationPolicy, NSControlSize, NSScrollView, NSSearchField,
        NSSearchFieldCell, NSSwitch, NSTextField, NSTitlebarSeparatorStyle, NSView, NSWindow,
        NSWindowToolbarStyle,
    };
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::layout::WindowSpec;
    use tessera_ui::{PreferencesHost, Timers};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// Slack for the color conversion of the bitmap, in 0..=255 steps.
    const TOLERANCE: i32 = 3;

    fn model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    fn adapter() -> AppKitRuntimeAdapter {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter
    }

    /// The preferences window open on `section` in English, invisible.
    fn present(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
        adapter.once_after(Duration::ZERO, Box::new(|| {}));
        spin();
        let window = crate::common::present_invisibly(
            adapter,
            MainThreadMarker::new().expect("the test owns the main thread"),
            section,
        );
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(
            minimum.width,
            f64::from(WindowSpec::PREFERENCES.height()).max(minimum.height),
        ));
        settle(&window);
        window
    }

    /// The view `view` is in.
    fn up(view: &NSView) -> Option<Retained<NSView>> {
        // SAFETY: `view` is alive on the main thread; the parent is retained by the result.
        unsafe { view.superview() }
    }
    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find(view, matches)
    }

    fn find_all(
        view: &NSView,
        matches: &dyn Fn(&NSView) -> bool,
        found: &mut Vec<Retained<NSView>>,
    ) {
        if view.isHidden() {
            return;
        }
        if matches(view) {
            found.push(view.retain());
        }
        for child in view.subviews() {
            find_all(&child, matches, found);
        }
    }

    /// The title bar has no separator, shows the page through it and is the compact unified kind.
    fn the_title_bar_is_unified_and_transparent(adapter: &AppKitRuntimeAdapter) {
        let window = present(adapter, SectionId::Mouse);
        assert_eq!(
            window.titlebarSeparatorStyle(),
            NSTitlebarSeparatorStyle::None,
            "no separator under the title bar"
        );
        assert!(
            window.titlebarAppearsTransparent(),
            "the page shows through the bar"
        );
        assert_eq!(window.toolbarStyle(), NSWindowToolbarStyle::UnifiedCompact);
        window.close();
    }

    /// The description is the first line of the document that scrolls.
    fn the_description_scrolls_with_the_page(adapter: &AppKitRuntimeAdapter) {
        let window = present(adapter, SectionId::Mouse);
        let content = window.contentView().expect("the window has content");
        let text = Localizer::with_locale("en").text("ui-header-desc-mouse");
        let description = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == text)
                && view.alphaValue() > 0.5
        })
        .expect("the page shows its description");
        let mut parent = up(&description);
        let mut scrolls = false;
        while let Some(view) = parent {
            if view.downcast_ref::<NSScrollView>().is_some() {
                scrolls = true;
                break;
            }
            parent = up(&view);
        }
        assert!(scrolls, "the description is inside the scroll area");
        window.close();
    }

    /// The switches of the rows are the small ones.
    fn the_row_switches_are_small(adapter: &AppKitRuntimeAdapter) {
        let window = present(adapter, SectionId::Mouse);
        let content = window.contentView().expect("the window has content");
        let mut switches = Vec::new();
        find_all(
            &content,
            &|view: &NSView| view.downcast_ref::<NSSwitch>().is_some(),
            &mut switches,
        );
        assert!(switches.len() >= 4, "the Mouse page has its switches");
        for switch in &switches {
            let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
            assert_eq!(switch.controlSize(), NSControlSize::Small);
            assert!(switch.frame().size.width < 50.0, "{:?}", switch.frame());
        }
        window.close();
    }

    /// The color at `x`, `y` (points from the top left of `view`) as 0..=255 channels.
    fn pixel(view: &NSView, x: f64, y: f64) -> [i32; 3] {
        let bounds = view.bounds();
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the view");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        #[allow(clippy::cast_precision_loss)]
        let scale = bitmap.pixelsWide() as f64 / bounds.size.width;
        #[allow(clippy::cast_possible_truncation)]
        let color = bitmap
            .colorAtX_y((x * scale) as isize, (y * scale) as isize)
            .expect("a pixel of the bitmap");
        #[allow(clippy::cast_possible_truncation)]
        [
            color.redComponent(),
            color.greenComponent(),
            color.blueComponent(),
        ]
        .map(|channel| (channel * 255.0).round() as i32)
    }

    fn near(found: [i32; 3], wanted: [i32; 3], what: &str) {
        assert!(
            found
                .iter()
                .zip(wanted)
                .all(|(found, wanted)| (found - wanted).abs() <= TOLERANCE),
            "{what}: drew {found:02x?}, wanted {wanted:02x?}"
        );
    }

    /// In both themes the card stands out from the page and the title bar is the page.
    fn the_card_rises_from_the_page_in_both_themes(adapter: &AppKitRuntimeAdapter) {
        let window = present(adapter, SectionId::Mouse);
        let frame_view = window
            .contentView()
            .and_then(|content| up(&content))
            .expect("the window has a frame view");
        let content = window.contentView().expect("the window has content");
        let card = find(&content, &|view: &NSView| {
            view.class().name().to_str() == Ok("TesseraPrefsCardView")
        })
        .expect("the Mouse page has its cards");
        // SAFETY: the appearance name statics are valid on macOS.
        for name in unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] } {
            window.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
            settle(&window);
            // A point inside the card that is neither its text nor its picture: 6 pt in from
            // the leading edge, a quarter of its height from the top (the middle can be the
            // hairline between two rows).
            let rect = card.convertRect_toView(card.bounds(), Some(&frame_view));
            let height = frame_view.bounds().size.height;
            let (x, y) = (
                rect.origin.x + 6.0,
                height - (rect.origin.y + rect.size.height * 0.75),
            );
            let width = frame_view.bounds().size.width;
            let drew_card = pixel(&frame_view, x, y);
            let drew_page = pixel(&frame_view, width - 40.0, height - 40.0);
            near(
                pixel(&frame_view, width / 2.0 + 60.0, 26.0),
                drew_page,
                "the title bar",
            );
            assert!(
                drew_card
                    .iter()
                    .zip(drew_page)
                    .any(|(card, page)| (card - page).abs() > TOLERANCE),
                "the card {drew_card:02x?} does not stand out from the page {drew_page:02x?}"
            );
        }
        window.close();
    }

    /// Editing a search box puts the field editor beside the magnifier, never over it: the
    /// text and the placeholder of the sidebar start after it (within the 2 pt line padding of
    /// the editor). The Shortcuts page searches with an entry of the tree, not a search box.
    fn the_search_text_starts_after_the_magnifier(adapter: &AppKitRuntimeAdapter) {
        let window = present(adapter, SectionId::Shortcuts);
        crate::common::take_focus(&window);
        let content = window.contentView().expect("the window has content");
        let mut fields = Vec::new();
        find_all(
            &content,
            &|view: &NSView| view.downcast_ref::<NSSearchField>().is_some(),
            &mut fields,
        );
        assert!(!fields.is_empty(), "the sidebar is a search box");
        for field in &fields {
            let field = field.downcast_ref::<NSSearchField>().expect("a search box");
            assert!(
                window.makeFirstResponder(Some(field)),
                "the search box takes the focus"
            );
            settle(&window);
            let editor = field.currentEditor().expect("the box is being edited");
            let magnifier = field
                .cell()
                .and_then(|cell| cell.downcast::<NSSearchFieldCell>().ok())
                .map(|cell| cell.searchButtonRectForBounds(field.bounds()))
                .expect("a search cell");
            let (text_x, magnifier_end) = (
                editor.frame().origin.x,
                magnifier.origin.x + magnifier.size.width,
            );
            assert!(
                text_x >= magnifier_end - 2.0,
                "the text starts at {text_x}, the magnifier ends at {magnifier_end}"
            );
        }
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = adapter();
        let mut failed = Vec::new();
        for (name, run) in [
            (
                "the_title_bar_is_unified_and_transparent",
                the_title_bar_is_unified_and_transparent as fn(&AppKitRuntimeAdapter),
            ),
            (
                "the_description_scrolls_with_the_page",
                the_description_scrolls_with_the_page,
            ),
            ("the_row_switches_are_small", the_row_switches_are_small),
            (
                "the_card_rises_from_the_page_in_both_themes",
                the_card_rises_from_the_page_in_both_themes,
            ),
            (
                "the_search_text_starts_after_the_magnifier",
                the_search_text_starts_after_the_magnifier,
            ),
        ] {
            if !run_case(mtm, name, || run(&adapter)) {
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
