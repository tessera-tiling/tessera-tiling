// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas and windows page: it ends at the window list, and the sample windows change only the preview.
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

    use crate::common::settle;

    use crate::new_pages::*;

    use objc2_app_kit::{NSAccessibility, NSSlider, NSStepper, NSTextField, NSView};

    use tessera_ui::preferences::navigation::SectionId;

    /// The Areas page ends at the
    /// window list. It has no "When moving" group and no card of monitor or main-pane
    /// settings; the Layouts page has a size slider and no group title for them.
    fn the_areas_page_ends_at_the_window_list(adapter: &Session) {
        use tessera_ui::preferences::sections::{
            AdjustmentDestination, destination_group_title, monitors_group_title,
        };
        adapter.switch_to("en");
        adapter.state.memory.set(true);
        adapter.state.monitors.set(true);
        let localizer = adapter.localizer();
        let titles = [
            destination_group_title(
                &localizer.text("ui-section-main-pane"),
                AdjustmentDestination::SavedInConfiguration,
                &localizer,
            ),
            monitors_group_title(&localizer),
        ];
        let gone = [localizer.text("ui-section-areas-on-move")];
        let shows = |content: &NSView, text: &str| {
            find(content, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == text)
                    || text_of(view.accessibilityLabel()) == text
            })
            .is_some()
        };
        let window = present(adapter, SectionId::Session);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        for text in titles.iter().chain(&gone) {
            assert!(
                !shows(&content, text),
                "the Areas page still has \"{text}\""
            );
        }
        window.close();

        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        // Layouts draws no title for the main pane or the monitors either: its controls live in
        // the preview card (83a053bd dropped the "Main pane (Saved)" line).
        for text in &titles {
            assert!(
                !shows(&content, text),
                "the Layouts page still has \"{text}\""
            );
        }
        // The size is the slider of the preview card.
        let name = localizer.text("ui-session-main-ratio-label");
        let slider = find(&content, &|view: &NSView| {
            view.downcast_ref::<NSSlider>().is_some() && text_of(view.accessibilityLabel()) == name
        })
        .unwrap_or_else(|| panic!("no slider named \"{name}\""));
        let slider = slider.downcast_ref::<NSSlider>().expect("a slider");
        slider.setDoubleValue(70.0);
        let action = slider.action().expect("the slider has an action");
        // SAFETY: the action and target are the ones the page wired to this control.
        assert!(unsafe { slider.sendAction_to(Some(action), slider.target().as_deref()) });
        settle(&window);
        assert_eq!(
            adapter.state.ratio.get(),
            70,
            "the Layouts slider sent the size"
        );
        window.close();
    }

    /// The sample windows of the preview card change the picture and send
    /// nothing; the windows of the main pane send one change. A count is a number the core
    /// declares a stepper: the box and the arrows, both named by the row.
    fn the_sample_windows_change_only_the_preview(adapter: &Session) {
        adapter.switch_to("en");
        let localizer = adapter.localizer();
        let window = present(adapter, SectionId::Layouts);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let stepper = |name: String| {
            let found = find(&content, &|view: &NSView| {
                view.downcast_ref::<NSStepper>().is_some()
                    && text_of(view.accessibilityLabel()) == name
            })
            .unwrap_or_else(|| panic!("the Layouts card has no stepper named \"{name}\""));
            found
                .downcast::<NSStepper>()
                .unwrap_or_else(|_| panic!("a stepper"))
        };
        let step = |stepper: &NSStepper, to: f64| {
            stepper.setDoubleValue(to);
            let action = stepper.action().expect("the stepper has an action");
            // SAFETY: the action and target are the ones the page wired to this control.
            assert!(unsafe { stepper.sendAction_to(Some(action), stepper.target().as_deref()) });
            settle(&window);
        };
        let before = adapter.state.changes.get();
        step(&stepper(localizer.text("ui-layouts-sample-windows")), 5.0);
        assert_eq!(
            adapter.state.changes.get(),
            before,
            "the sample windows send no change"
        );
        step(&stepper(localizer.text("ui-label-main-pane-count")), 2.0);
        assert_eq!(
            adapter.state.changes.get(),
            before + 1,
            "the main pane count sends one change"
        );
        window.close();
    }

    pub fn main() {
        let cases: [Case; 2] = [
            (
                "the_areas_page_ends_at_the_window_list",
                the_areas_page_ends_at_the_window_list,
            ),
            (
                "the_sample_windows_change_only_the_preview",
                the_sample_windows_change_only_the_preview,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
