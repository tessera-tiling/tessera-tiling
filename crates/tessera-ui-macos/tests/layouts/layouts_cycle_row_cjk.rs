// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts cycle rows: in Japanese the in-use tag never covers the layout name, and a click or
//! an Accessibility press on a row shows its layout.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{run_case, spin_pooled};
    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSEvent,
        NSEventModifierFlags, NSEventType, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSPoint, NSSize};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    fn shown(mtm: MainThreadMarker) -> Vec<Retained<NSWindow>> {
        NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .filter(|window| window.isVisible())
            .collect()
    }

    fn hide(window: &NSWindow) {
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
    }

    /// Opens the Layouts page in `locale` with the first layout of the cycle shown, at the size
    /// of the capture the overlap bug came from. The adapter keeps the window alive.
    fn open(
        mtm: MainThreadMarker,
        locale: &'static str,
    ) -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
        let model = move || {
            let mut model = crate::common::mac_model(&Localizer::with_locale(locale));
            model.per_workspace_layouts = false;
            model.selected_layout = model.layouts.active_cycle[0];
            model
        };
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        autoreleasepool(|_| {
            adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        });
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = shown(mtm)
            .into_iter()
            .next()
            .expect("the preferences window is on screen");
        hide(&window);
        window.setContentSize(NSSize::new(960.0, 780.0));
        spin_pooled();
        (adapter, window)
    }

    /// The list of the cycle and its rows, in order: the first view of the page shown that holds
    /// rows.
    fn cycle_rows(view: &NSView) -> Option<(Retained<NSView>, Vec<Retained<NSView>>)> {
        if view.isHidden() {
            return None;
        }
        let rows: Vec<Retained<NSView>> = view
            .subviews()
            .iter()
            .filter(|row| row.class().name().to_bytes() == b"TesseraTurningStack")
            .collect();
        if rows.len() > 1 {
            return Some((view.retain(), rows));
        }
        view.subviews().iter().find_map(|child| cycle_rows(&child))
    }

    /// The texts `view` shows, in order, outside `skip`.
    fn texts(view: &NSView, skip: &NSView, out: &mut Vec<String>) {
        if std::ptr::eq(view, skip) || view.isHidden() {
            return;
        }
        if let Some(field) = view.downcast_ref::<NSTextField>() {
            let text = field.stringValue().to_string();
            if !text.is_empty() {
                out.push(text);
            }
        }
        for child in view.subviews().iter() {
            texts(&child, skip, out);
        }
    }

    /// Whether the page shows `name` outside the cycle: the card of the layout shown.
    fn card_shows(content: &NSView, list: &NSView, name: &str) -> bool {
        let mut out = Vec::new();
        texts(content, list, &mut out);
        out.iter().any(|text| text == name)
    }

    /// A click of the mouse in the middle of `view`. The window finds the view under the point
    /// as it does for a real click, and that view gets the press of the button. The test app
    /// never becomes active, so `NSWindow` would keep a first click to make itself key.
    fn click(window: &NSWindow, view: &NSView) {
        let bounds = view.bounds();
        let middle = view.convertPoint_toView(
            NSPoint::new(
                bounds.origin.x + bounds.size.width / 2.0,
                bounds.origin.y + bounds.size.height / 2.0,
            ),
            None,
        );
        let content = window.contentView().expect("the window has content");
        // SAFETY: reading the frame view of a live window on the main thread.
        let frame = unsafe { content.superview() }.expect("the content sits in the window frame");
        let hit = frame
            .hitTest(middle)
            .expect("a view of the window is under the point");
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseDown,
            middle,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        )
        .expect("a mouse event");
        autoreleasepool(|_| hit.mouseDown(&event));
        spin_pooled();
    }

    fn a_press_on_a_row_shows_its_layout(mtm: MainThreadMarker) {
        let (_adapter, window) = open(mtm, "en");
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let (list, rows) = cycle_rows(&content).expect("the page shows the cycle");
        // A row reads the name of its layout first; its handle carries no text.
        let names: Vec<String> = rows
            .iter()
            .map(|row| {
                let mut out = Vec::new();
                texts(row, &list, &mut out);
                out.first()
                    .cloned()
                    .expect("a row shows the name of its layout")
            })
            .collect();
        assert!(
            card_shows(&content, &list, &names[0]) && !card_shows(&content, &list, &names[1]),
            "the card does not show the first layout of the cycle {names:?}: {:?}",
            {
                let mut out = Vec::new();
                texts(&content, &list, &mut out);
                out
            }
        );
        click(&window, &rows[1]);
        assert!(
            card_shows(&content, &list, &names[1]),
            "a click on the second row did not show {}",
            names[1]
        );
        for (place, row) in [(0, &rows[0]), (1, &rows[1])] {
            assert!(
                row.accessibilityPerformPress(),
                "row {place} takes no AXPress"
            );
            spin_pooled();
            assert!(
                card_shows(&content, &list, &names[place]),
                "an AXPress on row {place} did not show {}",
                names[place]
            );
        }
        assert!(
            rows[1].isAccessibilitySelected() && !rows[0].isAccessibilitySelected(),
            "the row of the layout shown does not read as selected"
        );
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    fn tag_never_covers_the_name(mtm: MainThreadMarker) {
        let (_adapter, window) = open(mtm, "ja");
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let (_, rows) = cycle_rows(&content).expect("the page shows the cycle");
        let mut tagged = 0;
        for row in &rows {
            let mut fields: Vec<Retained<NSTextField>> = Vec::new();
            crate::common::collect(row, &mut fields);
            // name, tag: the tag is the second field.
            let [name, tag] = fields.as_slice() else {
                continue;
            };
            tagged += 1;
            let name_text = name.stringValue().to_string();
            let (name_frame, tag_frame) = (
                name.convertRect_toView(name.bounds(), Some(row)),
                tag.convertRect_toView(tag.bounds(), Some(row)),
            );
            // A line squeezed under its font's line height is drawn over its neighbour.
            for (text, field, frame) in
                [(&name_text, name, name_frame), (&name_text, tag, tag_frame)]
            {
                let font = field.font().expect("a label has a font");
                let line = font.ascender() - font.descender();
                assert!(
                    frame.size.height + 0.5 >= line,
                    "{text}: \"{}\" has {frame:?}, a line is {line} high",
                    field.stringValue()
                );
            }
            let apart = tag_frame.origin.y >= name_frame.origin.y + name_frame.size.height - 0.5
                || name_frame.origin.y >= tag_frame.origin.y + tag_frame.size.height - 0.5
                || tag_frame.origin.x >= name_frame.origin.x + name_frame.size.width - 0.5;
            assert!(
                apart,
                "{name_text}: the tag {tag_frame:?} covers the name {name_frame:?}"
            );
        }
        assert!(tagged > 0, "no cycle row carries an in-use tag");
        for window in shown(mtm) {
            window.close();
        }
        spin_pooled();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let passed = [
            run_case(mtm, "tag_never_covers_the_name", || {
                tag_never_covers_the_name(mtm)
            }),
            run_case(mtm, "a_press_on_a_row_shows_its_layout", || {
                a_press_on_a_row_shows_its_layout(mtm)
            }),
        ];
        crate::common::finish(&passed);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
