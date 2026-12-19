// SPDX-License-Identifier: GPL-3.0-or-later
//! The Spacing page at the window's minimum content size, "Adjust each side" on: the unit
//! label after each typed distance ("pt") sits inside its card row, inside the row's inner
//! margin, in English, Brazilian Portuguese and German, and the box before it is named with it.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{Language, settle};

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSSwitch, NSTextField,
        NSView, NSWindow,
    };

    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The inner margin of a card row, between its edge and its control: the card pads its rows,
    /// so a row itself has none.
    const ROW_INSET: f64 = 0.0;

    /// Every shown view under `view` that `keep` picks.
    fn find_all(view: &NSView, keep: &dyn Fn(&NSView) -> bool, found: &mut Vec<Retained<NSView>>) {
        if view.isHidden() {
            return;
        }
        if keep(view) {
            found.push(view.retain());
        }
        for child in view.subviews() {
            find_all(&child, keep, found);
        }
    }

    /// The preferences window on Appearance at its minimum content size, invisible.
    fn present_at_minimum(
        mtm: MainThreadMarker,
        adapter: &AppKitRuntimeAdapter,
    ) -> Retained<NSWindow> {
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Spacing);
        window.setContentSize(window.contentMinSize());
        settle(&window);
        window
    }

    /// Turns "Adjust each side" on: the one distance gives way to a row of four fields.
    fn turn_on_each_side(window: &NSWindow) {
        let content = window.contentView().expect("the window has content");
        // The switch has no text in the tree, so it is the one the row's id names.
        let mut switches = Vec::new();
        find_all(
            &content,
            &|view| {
                view.downcast_ref::<NSSwitch>().is_some_and(|switch| {
                    switch.state() == 0
                        && view
                            .accessibilityIdentifier()
                            .is_some_and(|id| id.to_string() == "spacing.padding-sides")
                })
            },
            &mut switches,
        );
        let switch = switches
            .first()
            .and_then(|view| view.downcast_ref::<NSSwitch>())
            .expect("the Spacing page has the switch 'Adjust each side', off");
        let before = editable_fields(&content);
        // SAFETY: a switch of the page, on the main thread; its action is the page's own.
        unsafe { switch.performClick(None) };
        settle(window);
        // The four fields show, the one distance is hidden.
        assert_eq!(editable_fields(&content), before + 3);
    }

    fn editable_fields(content: &NSView) -> usize {
        let mut fields = Vec::new();
        find_all(content, &|view| is_text(view, true), &mut fields);
        fields.len()
    }

    fn is_text(view: &NSView, editable: bool) -> bool {
        view.downcast_ref::<NSTextField>()
            .is_some_and(|field| field.isEditable() == editable)
    }

    /// The typed box of `part`: the box itself, or the one its number control holds beside the
    /// knob. A box with a placeholder is a search box, not a number.
    fn typed_box(part: &NSView) -> Option<Retained<NSView>> {
        let typed = |view: &NSView| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.isEditable() && field.placeholderString().is_none())
        };
        if typed(part) {
            return Some(part.retain());
        }
        part.subviews()
            .iter()
            .find(|view| typed(view))
            .map(|view| view.retain())
    }

    /// Each shown unit label under `row` with the row that holds it: a label that shares its
    /// holder (a child of the row) with a typed box, after it. A holder whose field has a
    /// placeholder is a search box: its label is the ⌘K key, not a unit after a typed number.
    fn unit_labels(row: &NSView, found: &mut Vec<(Retained<NSView>, Retained<NSView>)>) {
        if row.isHidden() {
            return;
        }
        for holder in row.subviews() {
            let parts = holder.subviews();
            if !holder.isHidden() && parts.iter().any(|part| typed_box(&part).is_some()) {
                // A unit stands after its box; the name of a side stands above it.
                let after = parts
                    .iter()
                    .filter(|part| typed_box(part).is_some())
                    .map(|part| part.frame().origin.x + part.frame().size.width)
                    .fold(0.0, f64::max);
                for label in parts
                    .iter()
                    .filter(|part| is_text(part, false) && part.frame().origin.x >= after - 0.5)
                {
                    found.push((row.retain(), label.retain()));
                }
            }
            unit_labels(&holder, found);
        }
    }

    fn units_stay_inside_their_rows_at_the_minimum_size(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let language = Language::new("en");
        adapter.configure_preferences(
            language.model(),
            Rc::new({
                let language = language.clone();
                move || language.model()
            }),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let mut problems = Vec::new();
        for locale in ["en", "pt-BR", "de"] {
            language.switch_to(&adapter, locale);
            let window = present_at_minimum(mtm, &adapter);
            turn_on_each_side(&window);
            let mut labels = Vec::new();
            unit_labels(
                &window.contentView().expect("the window has content"),
                &mut labels,
            );
            assert!(
                !labels.is_empty(),
                "{locale}: Appearance shows a unit label"
            );
            for (row, label) in &labels {
                let frame = row.convertRect_fromView(label.bounds(), Some(label));
                let limit = row.bounds().size.width - ROW_INSET;
                // A label's frame reaches past its text by the alignment inset; layout aligns the text.
                let right = frame.origin.x + frame.size.width - label.alignmentRectInsets().right;
                let text = label
                    .downcast_ref::<NSTextField>()
                    .map(|label| label.stringValue().to_string())
                    .unwrap_or_default();
                if right > limit + 0.5 {
                    problems.push(format!(
                        "{locale}: unit {text:?} ends at {right} pt, past {limit} pt of its row"
                    ));
                }
                // VoiceOver reads the box by its name, not the unit after it.
                // SAFETY: a plain getter of a view of the window, on the main thread.
                let holder = unsafe { label.superview() };
                let field = holder
                    .and_then(|holder| holder.subviews().iter().find_map(|part| typed_box(&part)));
                let name = field
                    .and_then(|field| field.accessibilityLabel())
                    .map(|name| name.to_string())
                    .unwrap_or_default();
                if !name.contains(&text) {
                    problems.push(format!(
                        "{locale}: the box beside unit {text:?} is named {name:?}, without it"
                    ));
                }
            }
            window.close();
        }
        assert!(
            problems.is_empty(),
            "units out of their rows:\n{}",
            problems.join("\n")
        );
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        units_stay_inside_their_rows_at_the_minimum_size(mtm);
        println!("test units_stay_inside_their_rows_at_the_minimum_size ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
