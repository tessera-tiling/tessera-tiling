// SPDX-License-Identifier: GPL-3.0-or-later
//! Layouts cycle rows: a long in-use line never squeezes the grip or the picture, so every row
//! keeps its grip, picture and name in one column, and every row spans the list.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{run_case, spin_pooled};
    use std::rc::Rc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::{ClassType, MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBox, NSPopUpButton, NSTextField, NSView,
        NSWindow,
    };
    use objc2_foundation::{NSObjectProtocol, NSSize};
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{ArrangementChoice, OpenWindows, PreferencesChange};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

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

    fn open(mtm: MainThreadMarker) -> (AppKitRuntimeAdapter, Retained<NSWindow>) {
        let model = move || {
            let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
            model.per_workspace_layouts = false;
            model.selected_layout = model.layouts.active_cycle[0];
            model.arrangement = ArrangementChoice::IndependentPerOutput;
            model.outputs = vec![
                "Studio Display Pro Reference Monitor (Left Desk)".to_owned(),
                "Studio Display Pro Reference Monitor (Right Desk)".to_owned(),
            ];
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
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        window.setContentSize(NSSize::new(960.0, 780.0));
        spin_pooled();
        (adapter, window)
    }

    /// Every pull-down menu button of the page under `view`, as its class name.
    fn pull_downs(view: &NSView, found: &mut Vec<String>) {
        if view.isKindOfClass(NSPopUpButton::class())
            && let Some(popup) = view.downcast_ref::<NSPopUpButton>()
            && popup.pullsDown()
        {
            found.push(view.class().name().to_string_lossy().into_owned());
        }
        for child in view.subviews().iter() {
            pull_downs(&child, found);
        }
    }

    fn a_borderless_menu_button_has_no_face(mtm: MainThreadMarker) {
        let (_adapter, window) = open(mtm);
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let mut found = Vec::new();
        pull_downs(&content, &mut found);
        assert!(!found.is_empty(), "the page has a pull-down menu button");
        assert!(
            found.iter().all(|class| class != "TesseraFacePopUp"),
            "a borderless menu button draws no face: {found:?}"
        );
        for window in NSApplication::sharedApplication(mtm).windows().iter() {
            if window.isVisible() {
                window.close();
            }
        }
        spin_pooled();
    }

    fn the_columns_of_every_row_line_up(mtm: MainThreadMarker) {
        let (_adapter, window) = open(mtm);
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let (list, rows) = cycle_rows(&content).expect("the cycle rows are on the page");
        let list_width = list.frame().size.width;
        // The grip, the picture and the words of a row, each as its x and width in the row.
        let mut columns = Vec::new();
        for row in &rows {
            // The row's own label and its separator are not columns.
            let parts: Vec<_> = row
                .subviews()
                .iter()
                .filter(|part| {
                    !part.isKindOfClass(NSTextField::class()) && !part.isKindOfClass(NSBox::class())
                })
                .collect();
            assert!(parts.len() == 3, "grip, picture, words: {}", parts.len());
            let frame = row.frame();
            assert!(
                (frame.size.width - list_width).abs() <= 1.0,
                "the row spans the list: {:?} in {list_width}",
                frame.size
            );
            columns.push(
                parts
                    .iter()
                    .map(|part| (part.frame().origin.x, part.frame().size.width))
                    .collect::<Vec<_>>(),
            );
        }
        for (place, row) in columns.iter().enumerate() {
            for (column, (x, width)) in row.iter().enumerate() {
                let (first_x, first_width) = columns[0][column];
                assert!(
                    (x - first_x).abs() <= 1.0,
                    "row {place} column {column} starts at {x}, the first row at {first_x}"
                );
                if column < 2 {
                    assert!(
                        (width - first_width).abs() <= 1.0,
                        "row {place} column {column} is {width} wide, the first row {first_width}"
                    );
                }
            }
        }
        for window in NSApplication::sharedApplication(mtm).windows().iter() {
            if window.isVisible() {
                window.close();
            }
        }
        spin_pooled();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let passed = [
            run_case(mtm, "the_columns_of_every_row_line_up", || {
                the_columns_of_every_row_line_up(mtm)
            }),
            run_case(mtm, "a_borderless_menu_button_has_no_face", || {
                a_borderless_menu_button_has_no_face(mtm)
            }),
        ];
        crate::common::finish(&passed);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
