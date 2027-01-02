// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed numbers with a unit: on the Spacing page, the boxes and their units align across rows.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{run_case, settle, unfold};

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSPopUpButton, NSStackView, NSTextField,
        NSView, NSWindow,
    };

    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{
        LengthUnit, OpenWindows, PreferencesChange, length_unit_message_on,
    };
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Measure;
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;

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

    fn pairs(view: &NSView, unit: &str, found: &mut Vec<(Retained<NSView>, Retained<NSView>)>) {
        if view.isHidden() {
            return;
        }
        if let Some(stack) = view.downcast_ref::<NSStackView>() {
            let parts = stack.arrangedSubviews();
            for (control, label) in parts.iter().zip(parts.iter().skip(1)) {
                if !label.isHidden()
                    && label.downcast_ref::<NSTextField>().is_some_and(|field| {
                        !field.isEditable() && field.stringValue().to_string() == unit
                    })
                    && let Some(field) = crate::common::find_view(&control, &|view| {
                        !view.isHidden()
                            && view
                                .downcast_ref::<NSTextField>()
                                .is_some_and(|f| f.isEditable())
                    })
                {
                    found.push((field, label));
                }
            }
        }
        for child in view.subviews() {
            pairs(&child, unit, found);
        }
    }

    fn open(
        adapter: &AppKitRuntimeAdapter,
        mtm: MainThreadMarker,
        id: SectionId,
    ) -> Retained<NSWindow> {
        let window = crate::common::present_invisibly(adapter, mtm, id);
        settle(&window);
        unfold(&window);
        window
    }

    fn boxes_and_units_share_one_column(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let localizer = Localizer::with_locale("pt-BR");
        let mut model = crate::common::mac_model(&localizer);
        model.general.terms.length_unit = LengthUnit::Points;
        model.general.window_margins = true;
        let unit = localizer.text(length_unit_message_on(model.general.terms).as_str());
        adapter.configure_preferences(
            model.clone(),
            Rc::new(move || model.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let mut problems = Vec::new();
        let id = SectionId::Spacing;
        let window = open(&adapter, mtm, id);
        let mut found = Vec::new();
        pairs(
            &window.contentView().expect("the window has content"),
            &unit,
            &mut found,
        );
        let seen = found.len();
        // The number control ends at its box, or at the plus beside the box: that edge is
        // what the rows share (a stepper row starts its box earlier by the buttons it carries).
        let edges: Vec<(f64, f64, String)> = found
            .iter()
            .map(|(field, unit)| {
                let field_frame = field.convertRect_toView(field.bounds(), None);
                let unit_frame = unit.convertRect_toView(unit.bounds(), None);
                let mut end = field_frame.origin.x + field_frame.size.width;
                // SAFETY: the box is a live view of the window, read on the main thread.
                if let Some(holder) = unsafe { field.superview() } {
                    for part in holder.subviews() {
                        if part.downcast_ref::<objc2_app_kit::NSButton>().is_some() {
                            let frame = part.convertRect_toView(part.bounds(), None);
                            end = end.max(frame.origin.x + frame.size.width);
                        }
                    }
                }
                let text = unit
                    .downcast_ref::<NSTextField>()
                    .map(|label| label.stringValue().to_string())
                    .unwrap_or_default();
                (end, unit_frame.origin.x, text)
            })
            .collect();
        if let Some((field_x, unit_x, _)) = edges.first() {
            for (x, ux, text) in &edges {
                if (x - field_x).abs() > 0.5 || (ux - unit_x).abs() > 0.5 {
                    problems.push(format!(
                        "{id:?}: number ends at {x} pt and unit {text:?} at {ux} pt, not at {field_x} and {unit_x}"
                    ));
                }
            }
        }
        window.close();
        assert!(seen >= 2, "the {id:?} page shows boxes with units ({seen})");
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// The "More…" pop-up of a shortcut row is as wide as the core declares for a menu button
    /// (`Measure::SelectorWidth`), not as its longest item or as its row.
    fn more_popups_are_as_wide_as_the_core_declares(mtm: MainThreadMarker) {
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            crate::common::mac_model(&Localizer::with_locale("pt-BR")),
            Rc::new(|| crate::common::mac_model(&Localizer::with_locale("pt-BR"))),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = open(&adapter, mtm, SectionId::Shortcuts);
        unfold(&window);
        let mut found = Vec::new();
        find_all(
            &window.contentView().expect("the window has content"),
            &|view| {
                view.downcast_ref::<NSPopUpButton>()
                    .is_some_and(|popup| popup.pullsDown())
            },
            &mut found,
        );
        assert!(!found.is_empty(), "the Shortcuts page shows More… pop-ups");
        let declared = f64::from(AppKitTable.metric(Measure::SelectorWidth));
        for popup in &found {
            let width = popup.frame().size.width;
            assert!(
                (width - declared).abs() < 0.5,
                "More… pop-up is {width} pt wide, the core declares {declared} pt"
            );
        }
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "boxes_and_units_share_one_column",
                Box::new(move || boxes_and_units_share_one_column(mtm)),
            ),
            (
                "more_popups_are_as_wide_as_the_core_declares",
                Box::new(move || more_popups_are_as_wide_as_the_core_declares(mtm)),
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
