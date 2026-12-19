// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page: the three knob rows under the preview sit as close
//! as `.knobs` (a gap of 8 px, no row minimum) and the longest label keeps one
//! line.
//!
//! `harness = false`: the windows are `NSView`s that only exist on the process main thread.
//! The window is made transparent and click-through before the run loop can draw it.
//! Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{run_case, spin_pooled};
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSTextField};
    use objc2_foundation::NSSize;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;
    fn the_knob_rows_sit_close_and_keep_one_line(mtm: MainThreadMarker) {
        // pt-BR: its "Tamanho da área principal" is the label that wrapped in the capture.

        let model = || crate::common::mac_model(&Localizer::with_locale("pt-BR"));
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
        let window = NSApplication::sharedApplication(mtm)
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let minimum = window.contentMinSize();
        let available = window
            .screen()
            .expect("the preferences window has a screen")
            .visibleFrame()
            .size
            .height;
        window.setContentSize(NSSize::new(minimum.width, available.max(minimum.height)));
        for _ in 0..12 {
            window
                .contentView()
                .expect("content")
                .layoutSubtreeIfNeeded();
            spin_pooled();
        }
        let text = |id: &str| Localizer::with_locale("pt-BR").text(id);
        let mut fields: Vec<Retained<NSTextField>> = Vec::new();
        crate::common::collect(&window.contentView().expect("content"), &mut fields);
        let frame = |id: &str| {
            let wanted = text(id);
            let field = fields
                .iter()
                .find(|field| field.stringValue().to_string() == wanted)
                .unwrap_or_else(|| panic!("the Layouts page has no \"{wanted}\""));
            field.convertRect_toView(field.bounds(), None)
        };
        let sample = frame("ui-layouts-sample-windows");
        let count = frame("ui-label-main-pane-count");
        let ratio = frame("ui-session-main-ratio-label");
        let mid = |rect: &objc2_core_foundation::CGRect| rect.origin.y + rect.size.height / 2.0;
        let (first, second) = (mid(&sample) - mid(&count), mid(&count) - mid(&ratio));
        // Rows sit 33-41 pt apart; the rows of the card were 60+.
        // The tree puts the buttons of the card between the stepper of the sample windows
        // and the knobs of the main pane; the sample is above them.
        assert!(first > 0.0, "the sample windows are above the main pane");
        assert!(
            second.abs() <= 2.0 * f64::from(AppKitTable.metric(Measure::RowHeight)),
            "count to size rows: {second} pt apart"
        );
        assert!(
            ratio.size.height
                <= sample.size.height + f64::from(AppKitTable.metric(Measure::Hairline)),
            "\"{}\" wraps: {} pt tall beside {} pt",
            text("ui-session-main-ratio-label"),
            ratio.size.height,
            sample.size.height
        );
        for window in NSApplication::sharedApplication(mtm).windows() {
            window.close();
        }
        spin_pooled();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let name = "the_knob_rows_sit_close_and_keep_one_line";
        assert!(run_case(mtm, name, || {
            the_knob_rows_sit_close_and_keep_one_line(mtm)
        }));
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
