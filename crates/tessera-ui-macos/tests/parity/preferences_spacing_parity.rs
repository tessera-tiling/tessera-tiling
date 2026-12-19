// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed numbers on Appearance and on the folds of Layouts use the sizes declared by the core:
//! number boxes rest at the table's value width, while the four side boxes fill their columns.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::run_case;
    use crate::common::settle;
    use crate::common::unfold;

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSTextAlignment,
        NSTextField, NSView, NSWindow,
    };

    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_tables::macos::AppKitTable;

    /// The width the table gives a number box.
    fn number_width() -> f64 {
        f64::from(AppKitTable.metric(Measure::ValueWidth))
    }

    fn typed(view: &NSView) -> Option<&NSTextField> {
        view.downcast_ref::<NSTextField>().filter(|field| {
            field.isEditable()
                && (field.placeholderString().is_none()
                    || field
                        .accessibilityIdentifier()
                        .is_some_and(|id| id.to_string() == "layouts.resize-interval"))
        })
    }

    /// Every shown typed number box under `view`.
    fn boxes(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        if view.isHidden() {
            return;
        }
        if typed(view).is_some() {
            found.push(view.retain());
        }
        for child in view.subviews() {
            boxes(&child, found);
        }
    }

    fn adapter() -> AppKitRuntimeAdapter {
        adapter_with(&[])
    }

    /// The adapter with a session of the monitors `outputs`.
    fn adapter_with(outputs: &[&str]) -> AppKitRuntimeAdapter {
        let outputs: Vec<String> = outputs.iter().map(|name| (*name).to_owned()).collect();
        let model = move || {
            let mut model = crate::common::mac_model(&Localizer::with_locale("pt-BR"));
            model.outputs = outputs.clone();
            // Unequal sides start the page with its four sides shown.
            model.general.screen_padding.top += 1;
            model
        };
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(),
            Rc::new(model.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        adapter
    }

    fn open(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
        id: SectionId,
    ) -> Retained<NSWindow> {
        let window = crate::common::present_invisibly(adapter, mtm, id);
        settle(&window);
        window
    }

    /// Every number box is right-aligned; side boxes fill their columns instead of resting at 76 pt.
    fn assert_boxes(window: &NSWindow, page: &str, least: usize) {
        let mut found = Vec::new();
        boxes(
            &window.contentView().expect("the window has content"),
            &mut found,
        );
        assert!(
            found.len() >= least,
            "{page} shows {least} typed numbers, found {}",
            found.len()
        );
        let mut problems = Vec::new();
        // Only the sides of the uneven padding are boxes here: a knob and its box stand elsewhere.
        let mut sides = 0;
        for view in &found {
            let field = typed(view).expect("a typed box");
            let width = view.frame().size.width;
            let side = view.accessibilityIdentifier().is_some_and(|id| {
                matches!(
                    id.to_string().as_str(),
                    "spacing.padding-top"
                        | "spacing.padding-right"
                        | "spacing.padding-bottom"
                        | "spacing.padding-left"
                )
            });
            if side {
                sides += 1;
                // SAFETY: a plain getter, on the main thread.
                let column = unsafe { view.superview() }.expect("the side has a column");
                if (width - column.frame().size.width).abs() > 0.5 {
                    problems.push(format!("{page}: a side box does not fill its column"));
                }
            }
            let number = number_width();
            if (!side && (width - number).abs() > 0.5) || (side && width < number) {
                problems.push(format!(
                    "{page}: a box {:?} is {width} pt wide",
                    view.accessibilityIdentifier().map(|i| i.to_string())
                ));
            }
            if field.alignment() != NSTextAlignment::Right {
                problems.push(format!(
                    "{page}: the box {:?} is not right-aligned",
                    field.stringValue().to_string()
                ));
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
        if page == "Appearance" {
            assert_eq!(sides, 4, "the four side boxes are shown");
        }
    }

    fn appearance_boxes_are_number_boxes(mtm: MainThreadMarker) {
        let adapter = adapter();
        let window = open(&adapter, mtm, SectionId::Spacing);
        // The margin size and the distance of the edges: a knob and its box each.
        assert_boxes(&window, "Appearance", 2);
        window.close();
    }

    fn the_side_rows_have_medium_titles(mtm: MainThreadMarker) {
        let adapter = adapter();
        let window = open(&adapter, mtm, SectionId::Spacing);
        crate::common::assert_medium(
            &window,
            &Localizer::with_locale("pt-BR"),
            &["ui-label-padding-sides", "ui-label-padding-each-side"],
        );
        window.close();
    }

    /// CSS weight of a group title in the prototype.
    const SEMIBOLD: u32 = 600;

    fn the_layouts_row_titles_are_medium(mtm: MainThreadMarker) {
        let adapter = adapter_with(&["display-1", "display-2"]);
        let window = open(&adapter, mtm, SectionId::Layouts);
        crate::common::assert_medium(
            &window,
            &Localizer::with_locale("pt-BR"),
            &["ui-label-independent-per-output"],
        );
        // The prototype's `.group > h3` is semibold (600): the group title outweighs a row's.
        crate::common::assert_weight(
            &window,
            &Localizer::with_locale("pt-BR"),
            &["ui-section-layouts-custom"],
            SEMIBOLD,
        );
        window.close();
    }

    fn layouts_boxes_are_number_boxes(mtm: MainThreadMarker) {
        let adapter = adapter();
        let window = open(&adapter, mtm, SectionId::Layouts);
        unfold(&window);
        // The resize step, the minimum width and height, the most windows.
        assert_boxes(&window, "Layouts", 4);
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "layouts_boxes_are_number_boxes",
                Box::new(move || layouts_boxes_are_number_boxes(mtm)),
            ),
            (
                "appearance_boxes_are_number_boxes",
                Box::new(move || appearance_boxes_are_number_boxes(mtm)),
            ),
            (
                "the_side_rows_have_medium_titles",
                Box::new(move || the_side_rows_have_medium_titles(mtm)),
            ),
            (
                "the_layouts_row_titles_are_medium",
                Box::new(move || the_layouts_row_titles_are_medium(mtm)),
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
