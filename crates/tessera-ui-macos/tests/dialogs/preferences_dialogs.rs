// SPDX-License-Identifier: GPL-3.0-or-later
//! The secondary surfaces of the Preferences window realize what the core declares: the
//! "Restore layouts?" question and the rule editor open as sheets of the window, as wide as
//! their node's size names in the AppKit table, with the buttons in the tree's order, Return on
//! the default button and Escape on the escape button the node names, the confirm button drawn
//! prominent but never the default.
//!
//! `harness = false`: the window is `NSView`s that only exist on the process main thread. It
//! is made transparent and click-through before the run loop can draw it and closed at the end.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{ESCAPE_KEY_CODE, RETURN_KEY_CODE, run_case, spin_pooled};
    use objc2::MainThreadMarker;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2_app_kit::{
        NSAccessibility, NSAppearanceCustomization, NSApplication, NSApplicationActivationPolicy,
        NSBox, NSButton, NSColor, NSColorSpace, NSEvent, NSEventModifierFlags, NSEventType,
        NSImageView, NSScrollView, NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_core_foundation::CGPoint;
    use objc2_foundation::NSString;
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::dialogs::{
        add_to_cycle, behavior, reset_layouts, window_id,
    };
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::{Size, TranslationTable, dialog_size, dialog_size_within};
    use tessera_ui::toolkit::names::{Measure, Spacing};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;

    const ENTER: &str = "\r";

    /// Types `key` (`code`) into `window`, as the keyboard would.
    /// Whether the face of `button` is the accent in force, as the core fills a main action.
    fn is_filled(button: &NSButton) -> bool {
        let dark = button
            .effectiveAppearance()
            .name()
            .to_string()
            .contains("Dark");
        let accent =
            tessera_ui::accent::raw_accent_in_force(dark).expect("the adapter reported one");
        let wanted = tessera_ui::accent::accent_fill(accent).0;
        button
            .layer()
            .and_then(|layer| layer.backgroundColor())
            .and_then(|fill| NSColor::colorWithCGColor(&fill))
            .and_then(|fill| fill.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
            .is_some_and(|fill| {
                [
                    fill.redComponent(),
                    fill.greenComponent(),
                    fill.blueComponent(),
                ]
                .into_iter()
                .zip(wanted)
                .all(|(found, wanted)| (found * 255.0 - f64::from(wanted)).abs() <= 1.0)
            })
    }

    fn press_key(window: &NSWindow, key: &str, code: u16) {
        let key = NSString::from_str(key);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            CGPoint::ZERO,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            &key,
            &key,
            false,
            code,
        )
        .expect("a key event");
        autoreleasepool(|_| window.sendEvent(&event));
        spin_pooled();
    }

    /// Opens the question over `window` and returns its sheet.
    fn ask(adapter: &AppKitRuntimeAdapter, window: &NSWindow) -> Retained<NSWindow> {
        autoreleasepool(|_| adapter.activate_action(tessera_ui::RESET_LAYOUTS_ACTION));
        spin_pooled();
        // The sheet slides down from the top of its owner; its frame is final when that ends.
        crate::common::spin_for(1.0);
        let sheet = window
            .attachedSheet()
            .expect("the question is a sheet of the Preferences window");
        crate::common::make_invisible(&sheet);
        sheet
    }

    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find_any(view, matches)
    }

    fn titled(view: &NSView, title: &str) -> Retained<NSButton> {
        crate::common::titled(view, title).unwrap_or_else(|| panic!("no button \"{title}\""))
    }

    /// The alignment rect, in window coordinates, of the label that shows `text`: where its
    /// glyphs line up, the rect a stack places (a label's frame reaches 2 pt past it each side).
    fn text_frame(view: &NSView, text: &str) -> objc2_core_foundation::CGRect {
        let label = find(view, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == text)
        })
        .unwrap_or_else(|| panic!("no text \"{text}\""));
        label.convertRect_toView(label.alignmentRectForFrame(label.bounds()), None)
    }

    /// A model on the macOS design, as the application builds it.
    fn mac_model() -> PreferencesModel {
        crate::common::mac_model(&Localizer::with_locale("en"))
    }

    /// The preferences window open on `section`, invisible.
    fn open(
        mtm: MainThreadMarker,
        section: SectionId,
        accent: Option<[u8; 3]>,
    ) -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            mac_model(),
            Rc::new(mac_model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        if let Some(accent) = accent {
            tessera_ui::accent::report_system_accent(accent);
        }
        let window = crate::common::present(&adapter, mtm, section);
        window.makeKeyWindow();
        (adapter, window)
    }

    /// The width the core's node names, in the AppKit table.
    fn declared_width(window: &NSWindow, measure: Measure) -> f64 {
        let screen = window
            .screen()
            .map_or(f64::MAX, |screen| screen.visibleFrame().size.width);
        f64::from(AppKitTable.metric(measure)).min(screen)
    }

    /// The question is a sheet of the Preferences window, `FormDialogWidth` wide, fixed in size;
    /// its cancel button comes before the confirm button on one line, Escape presses cancel,
    /// Enter presses nothing that confirms, and confirm is drawn prominent.
    fn the_question_is_the_sheet_the_core_declares(mtm: MainThreadMarker, accent: [u8; 3]) {
        let (adapter, window) = open(mtm, SectionId::About, Some(accent));
        let node = reset_layouts(&window_id());
        let declared = dialog_size(&node.layout, &AppKitTable);
        let sheet = ask(&adapter, &window);
        let content = sheet.contentView().expect("the question has content");
        assert_eq!(
            content.frame().size.width,
            f64::from(
                dialog_size_within(
                    &node.layout,
                    &AppKitTable,
                    window.screen().map(|screen| {
                        let frame = screen.visibleFrame();
                        Size {
                            width: frame.size.width as u32,
                            height: frame.size.height as u32,
                        }
                    }),
                )
                .width
            ),
            "the question is as wide as its node declares"
        );
        assert_eq!(declared.width, AppKitTable.metric(Measure::FormDialogWidth));
        // The core declares the question centred on its owner (`Anchor::Center`); the system
        // places a sheet there on macOS and the library does not move it.
        let owner = window.frame();
        let frame = sheet.frame();
        assert!(
            ((frame.origin.x + frame.size.width / 2.0) - (owner.origin.x + owner.size.width / 2.0))
                .abs()
                <= 1.0,
            "the question is centred across its owner: sheet {frame:?} owner {owner:?}"
        );
        let rule = behavior(&node).expect("a question acts as a window");
        assert_eq!(
            sheet.styleMask().contains(NSWindowStyleMask::Resizable),
            rule.resizable,
            "resizing is what the core declares"
        );

        let localizer = Localizer::with_locale("en");
        let cancel = titled(&content, &localizer.text("ui-reset-layouts-cancel"));
        let confirm = titled(&content, &localizer.text("ui-reset-layouts-confirm"));
        let (cancel_frame, confirm_frame) = (
            cancel.convertRect_toView(cancel.bounds(), None),
            confirm.convertRect_toView(confirm.bounds(), None),
        );
        assert!(
            cancel_frame.origin.x + cancel_frame.size.width <= confirm_frame.origin.x,
            "cancel comes before confirm, in the tree's order"
        );
        assert_eq!(
            (cancel_frame.origin.y + cancel_frame.size.height / 2.0).round(),
            (confirm_frame.origin.y + confirm_frame.size.height / 2.0).round(),
            "the two buttons share one line"
        );
        assert!(
            cancel.keyEquivalent().to_string() != ENTER,
            "cancel beside a prominent confirm is not drawn as the system default"
        );
        let (title_frame, body_frame) = (
            text_frame(&content, &localizer.text("ui-reset-layouts-confirm-title")),
            text_frame(&content, &localizer.text("ui-reset-layouts-confirm-body")),
        );
        assert!(
            title_frame.origin.y > body_frame.origin.y
                && body_frame.origin.y > cancel_frame.origin.y + cancel_frame.size.height,
            "the title leads, then the body, then the buttons"
        );
        assert!(
            confirm_frame.origin.x - (cancel_frame.origin.x + cancel_frame.size.width)
                >= f64::from(AppKitTable.spacing(Spacing::Tight)),
            "the two buttons do not touch"
        );
        // The buttons end the line inside core-declared question padding, as far from trailing
        // and bottom edges as the text is from the leading edge.
        let pad = f64::from(
            AppKitTable.spacing(
                reset_layouts(&window_id())
                    .layout
                    .pad
                    .expect("a question declares its padding"),
            ),
        );
        let area = content.convertRect_toView(content.bounds(), None);
        assert_eq!(
            area.size.width,
            f64::from(AppKitTable.metric(Measure::FormDialogWidth)),
            "the sheet is as wide as the core declares"
        );
        let close = |a: f64, b: f64| (a - b).abs() <= 1.0;
        assert!(
            close(
                area.origin.x + area.size.width
                    - (confirm_frame.origin.x + confirm_frame.size.width),
                pad
            ),
            "the confirm button ends one padding from the trailing edge: {confirm_frame:?} in {area:?}"
        );
        assert!(
            close(cancel_frame.origin.y - area.origin.y, pad),
            "the buttons stand one padding above the bottom edge: {cancel_frame:?} in {area:?}"
        );
        assert!(
            close(title_frame.origin.x - area.origin.x, pad),
            "the title stands one padding from the leading edge: {title_frame:?} in {area:?}, \
             body {body_frame:?}, cancel {cancel_frame:?}"
        );
        assert_ne!(
            confirm.keyEquivalent().to_string(),
            ENTER,
            "Enter never confirms a question"
        );
        assert!(
            is_filled(&confirm),
            "the confirm button is drawn prominent, as the tree declares"
        );
        assert!(!is_filled(&cancel), "cancel is the plain button");

        press_key(&sheet, ENTER, RETURN_KEY_CODE);
        assert!(
            window.attachedSheet().is_none(),
            "Return presses cancel and answers the question"
        );
        let sheet = ask(&adapter, &window);
        press_key(&sheet, "\u{1b}", ESCAPE_KEY_CODE);
        assert!(
            window.attachedSheet().is_none(),
            "Escape presses the button the node names and answers the question"
        );
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the answer failed: {failures:?}");
        window.close();
    }

    /// The sheet that adds a layout keeps the margin of the prototype's layer under its foot.
    fn the_gallery_sheet_keeps_a_margin_under_its_foot(mtm: MainThreadMarker) {
        let (_adapter, window) = open(mtm, SectionId::Layouts, None);
        spin_pooled();
        let content = window.contentView().expect("the window has content");
        let label = Localizer::with_locale("en").text("ui-layouts-add-layout");
        let add = find(&content, &|view| {
            view.downcast_ref::<NSButton>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|text| text.to_string() == label)
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .expect("the add layout button");
        // SAFETY: the button and its target live on the main thread.
        unsafe { add.performClick(None) };
        spin_pooled();
        let sheet = window.attachedSheet().expect("the gallery is a sheet");
        crate::common::make_invisible(&sheet);
        let room = window.contentLayoutRect().size.height;
        assert!(
            sheet.frame().size.height <= room - 16.0 + 1.0,
            "the gallery keeps 16 pt under its foot: sheet {} of window content {room}",
            sheet.frame().size.height
        );
        window.close();
    }

    /// The gallery is as tall as its layouts, no shorter than the height its node declares and
    /// no taller than the screen; what does not fit scrolls inside it.
    fn the_gallery_fits_its_layouts_up_to_the_screen_and_scrolls(mtm: MainThreadMarker) {
        let (_adapter, window) = open(mtm, SectionId::Layouts, None);
        spin_pooled();
        let content = window.contentView().expect("the window has content");
        let label = Localizer::with_locale("en").text("ui-layouts-add-layout");
        let add = find(&content, &|view| {
            view.downcast_ref::<NSButton>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|text| text.to_string() == label)
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .expect("the add layout button");
        // SAFETY: the button and its target live on the main thread.
        unsafe { add.performClick(None) };
        spin_pooled();
        let sheet = window.attachedSheet().expect("the gallery is a sheet");
        crate::common::make_invisible(&sheet);
        let available = window
            .screen()
            .expect("the owner has a screen")
            .visibleFrame();
        assert!(
            sheet.frame().size.height <= available.size.height,
            "the gallery must fit inside the available screen"
        );
        let room = window.contentLayoutRect().size.height;
        let content = sheet.contentView().expect("the gallery has content");
        let scroll = find(&content, &|view| {
            view.downcast_ref::<NSScrollView>().is_some()
        })
        .and_then(|view| view.downcast::<NSScrollView>().ok())
        .expect("the layouts scroll inside the gallery");
        let layouts = scroll
            .documentView()
            .expect("the scroll holds the layouts")
            .fittingSize()
            .height;
        let least = add_to_cycle(&window_id(), &[], &DrawnValues::DEFAULT)
            .layout
            .min_height
            .map_or(0.0, |name| f64::from(AppKitTable.metric(name)));
        let height = content.frame().size.height;
        assert!(
            (height
                - layouts
                    .ceil()
                    .max(least)
                    .min(available.size.height)
                    .min(room - 16.0))
            .abs()
                <= 1.0,
            "the gallery is as tall as its layouts ({layouts}), at least {least}, inside the \
             screen ({}) and the window less its margin ({room}): {height}",
            available.size.height
        );
        fn shortest(view: &NSView, least: f64) -> f64 {
            let own = view.downcast_ref::<NSBox>().is_some()
                && view.bounds().size.width < f64::from(AppKitTable.metric(Measure::CardMinWidth))
                && find(view, &|child| child.downcast_ref::<NSImageView>().is_some()).is_some();
            let least = if own {
                least.min(view.frame().size.height)
            } else {
                least
            };
            view.subviews()
                .iter()
                .fold(least, |least, sub| shortest(&sub, least))
        }
        let shortest_card = shortest(&content, f64::MAX);
        let card = find(&content, &|view| {
            view.downcast_ref::<NSBox>().is_some()
                && view.bounds().size.width < f64::from(AppKitTable.metric(Measure::CardMinWidth))
                && find(view, &|child| child.downcast_ref::<NSImageView>().is_some()).is_some()
                // A card stretched across a row whose other cards wrap their names holds its
                // rows at the top, as `.catalog button` does: only a card its content fills
                // has the padding below its name, and that is the shortest of the gallery.
                && view.frame().size.height <= shortest_card + 1.0
                && find(view, &|child| {
                    child
                        .downcast_ref::<NSTextField>()
                        .is_some_and(|field| !field.stringValue().is_empty())
                })
                .is_some()
        })
        .expect("a gallery card with a picture and a name");
        let name = find(&card, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| !field.stringValue().is_empty())
        })
        .expect("the card name");
        let bottom = card.convertRect_toView(card.bounds(), None).origin.y;
        let name_bottom = name.convertRect_toView(name.bounds(), None).origin.y;
        assert!(
            (name_bottom - bottom - f64::from(DrawnValues::DEFAULT.layouts.catalog_padding)).abs()
                <= f64::from(AppKitTable.metric(Measure::Hairline)),
            "the gallery card has {} pt of space below its name",
            name_bottom - bottom
        );
        if layouts.ceil() > height + 1.0 {
            assert!(
                scroll.documentView().expect("layouts").frame().size.height
                    > scroll.contentView().frame().size.height,
                "the layouts that do not fit scroll inside the sheet"
            );
        }
        press_key(&sheet, "\u{1b}", ESCAPE_KEY_CODE);
        assert!(
            window.attachedSheet().is_none(),
            "Escape closes the gallery"
        );
        window.close();
    }

    /// The rule editor is a sheet of the Preferences window, `FormDialogWidth` wide and no
    /// shorter than `FormDialogMinHeight`; Escape presses its close button and Enter its Save.
    fn the_rule_editor_is_the_dialog_the_core_declares(mtm: MainThreadMarker, accent: [u8; 3]) {
        let (_adapter, window) = open(mtm, SectionId::Rules, Some(accent));
        let localizer = Localizer::with_locale("en");
        let page = window.contentView().expect("the window has content");
        let new_rule = titled(&page, &localizer.text("ui-rules-new"));
        assert!(
            new_rule.isEnabled(),
            "the page button is on, so its fill is the full accent"
        );
        assert!(
            is_filled(&new_rule),
            "a prominent page button fills with the accent colour"
        );
        assert_ne!(
            new_rule.keyEquivalent().to_string(),
            ENTER,
            "a page button does not take Return"
        );
        // SAFETY: a button of the page, on the main thread; its action is the page's own.
        autoreleasepool(|_| unsafe { new_rule.performClick(None) });
        spin_pooled();
        let sheet = window
            .attachedSheet()
            .expect("the rule editor is a sheet of the Preferences window");
        crate::common::make_invisible(&sheet);
        let content = sheet.contentView().expect("the editor has content");
        assert_eq!(
            content.frame().size.width,
            declared_width(&window, Measure::FormDialogWidth),
            "the editor is as wide as its node declares"
        );
        assert!(
            content.frame().size.height
                >= f64::from(AppKitTable.metric(Measure::FormDialogMinHeight)),
            "the editor is no shorter than its node declares"
        );
        assert!(!sheet.styleMask().contains(NSWindowStyleMask::Resizable));
        let save = titled(&content, &localizer.text("ui-rule-editor-save"));
        assert!(
            !is_filled(&save),
            "a main action that is off does not show the full accent"
        );
        assert!(
            !save.isEnabled(),
            "Save is off on an empty form, as the core says"
        );
        // AppKit takes the Return key off the default button while a text box edits (the
        // application field holds the focus), so the default is read from the window.
        let default = sheet.defaultButtonCell();
        assert!(
            default.is_some_and(|cell| save
                .cell()
                .is_some_and(|own| std::ptr::addr_eq(&*own, &*cell))),
            "Enter presses the button the core names as the default"
        );
        press_key(&sheet, ENTER, RETURN_KEY_CODE);
        assert!(
            window.attachedSheet().is_some(),
            "Return presses only Save, which is off: the editor stays"
        );
        press_key(&sheet, "\u{1b}", ESCAPE_KEY_CODE);
        assert!(
            window.attachedSheet().is_none(),
            "Escape presses the button the node names and closes the editor"
        );
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "the_gallery_fits_its_layouts_up_to_the_screen_and_scrolls",
                Box::new(move || the_gallery_fits_its_layouts_up_to_the_screen_and_scrolls(mtm)),
            ),
            (
                "the_gallery_sheet_keeps_a_margin_under_its_foot",
                Box::new(move || the_gallery_sheet_keeps_a_margin_under_its_foot(mtm)),
            ),
            (
                "the_question_is_the_sheet_the_core_declares",
                Box::new(move || {
                    crate::common::with_system_accents(mtm, |accent| {
                        the_question_is_the_sheet_the_core_declares(mtm, accent)
                    })
                }),
            ),
            (
                "the_rule_editor_is_the_dialog_the_core_declares",
                Box::new(move || {
                    crate::common::with_system_accents(mtm, |accent| {
                        the_rule_editor_is_the_dialog_the_core_declares(mtm, accent)
                    })
                }),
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
