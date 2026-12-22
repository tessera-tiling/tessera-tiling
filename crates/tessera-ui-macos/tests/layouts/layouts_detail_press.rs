// SPDX-License-Identifier: GPL-3.0-or-later
//! The native controls of the layout card, used one by one: each sends its change to the
//! session, and the card shows the value the session then has.

#[cfg(target_os = "macos")]
mod native {
    use std::cell::RefCell;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{DowncastTarget, MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSButton, NSControl, NSControlStateValueOn, NSSlider, NSStepper,
        NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSString, ns_string};
    use tessera_core::layout::LayoutId;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::layouts::RATIO_PRESETS;
    use tessera_ui::preferences::{ArrangementChoice, PreferencesChange, PreferencesModel};

    use crate::common;

    fn root(window: &NSWindow) -> Retained<NSView> {
        window.contentView().expect("the window has content")
    }

    /// The shown control of type `T` that VoiceOver calls `label`.
    fn named<T: Message + DowncastTarget>(window: &NSWindow, label: &str) -> Retained<T> {
        common::find(&root(window), &|view| {
            view.downcast_ref::<T>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|name| name.to_string() == label)
        })
        .and_then(|view| view.downcast::<T>().ok())
        .unwrap_or_else(|| panic!("no control named {label:?}"))
    }

    /// Sends the action of `control` to its target, as AppKit does after the user's input.
    fn send(control: &NSControl) {
        // SAFETY: the action and target are the ones the page wired to this control.
        assert!(unsafe { control.sendAction_to(control.action(), control.target().as_deref()) });
        common::spin();
    }

    fn press(button: &NSButton) {
        // SAFETY: a button of the window, on the main thread; its action is the page's own.
        unsafe { button.performClick(None) };
        common::spin();
    }

    fn step_up(window: &NSWindow, label: &str) {
        let stepper: Retained<NSStepper> = named(window, label);
        stepper.setDoubleValue(stepper.doubleValue() + stepper.increment());
        send(&stepper);
    }

    fn field(window: &NSWindow, label: &str) -> String {
        named::<NSTextField>(window, label)
            .stringValue()
            .to_string()
    }

    /// The session as the page reads it: `change` applied to what it holds.
    fn apply(model: &mut PreferencesModel, change: PreferencesChange) {
        match change {
            PreferencesChange::SelectLayout(layout) => model.selected_layout = layout,
            PreferencesChange::SetMainPaneCount(count) => model.main_pane_count = count,
            PreferencesChange::SetMainPaneRatio(ratio) => model.main_pane_ratio_percent = ratio,
            PreferencesChange::SetWindowResizeStep(step) => model.layouts.window_resize_step = step,
            PreferencesChange::SetLayoutCycle(cycle) => model.layouts.active_cycle = cycle,
            other => panic!("the card asked for {other:?}"),
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let mut model = common::mac_model(&tessera_i18n::Localizer::with_locale("en"));
        model.arrangement = ArrangementChoice::IndependentPerOutput;
        model.outputs = vec!["Built-in Retina Display".into(), "DELL S2721DGF".into()];
        model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Column, LayoutId::Grid];
        model.selected_layout = LayoutId::Tall;
        model.main_pane_count = 1;
        model.main_pane_ratio_percent = 50;
        let held = Rc::new(RefCell::new(model));
        let (read, write) = (Rc::clone(&held), Rc::clone(&held));
        let (_adapter, window) = common::window_over(
            Rc::new(move || read.borrow().clone()),
            Rc::new(move |change| {
                apply(&mut write.borrow_mut(), change);
                Ok(())
            }),
            SectionId::Layouts,
            mtm,
        );
        common::settle(&window);

        for percent in RATIO_PRESETS {
            let title = format!("{percent}%");
            press(&common::chip(&root(&window), &title).expect("the preset is shown"));
            assert_eq!(held.borrow().main_pane_ratio_percent, percent);
            let slider: Retained<NSSlider> = named(&window, "Main pane size");
            assert_eq!(slider.integerValue(), percent as isize);
            let chip = common::chip(&root(&window), &title).expect("the preset is shown");
            assert_eq!(chip.state(), NSControlStateValueOn, "{title}");
        }

        let slider: Retained<NSSlider> = named(&window, "Main pane size");
        slider.setIntegerValue(40);
        send(&slider);
        assert_eq!(held.borrow().main_pane_ratio_percent, 40);
        assert_eq!(
            named::<NSSlider>(&window, "Main pane size").integerValue(),
            40
        );

        step_up(&window, "Windows in main pane");
        assert_eq!(held.borrow().main_pane_count, 2);
        assert_eq!(field(&window, "Windows in main pane"), "2");

        let sample: u32 = field(&window, "Sample windows").parse().expect("a number");
        step_up(&window, "Sample windows");
        assert_eq!(field(&window, "Sample windows"), (sample + 1).to_string());

        let step: Retained<NSTextField> = named(&window, "Resize step");
        step.setStringValue(ns_string!("12"));
        send(&step);
        assert!((held.borrow().layouts.window_resize_step - 12.0).abs() < 1e-9);
        assert_eq!(field(&window, "Resize step"), "12");

        press(&common::titled(&root(&window), "Remove").expect("the button is shown"));
        assert_eq!(
            held.borrow().layouts.active_cycle,
            [LayoutId::Column, LayoutId::Grid]
        );

        // The next card is not in use: its main pane is not offered until it is.
        assert!(!named::<NSSlider>(&window, "Main pane size").isEnabled());
        let wanted = NSString::from_str("Use");
        let button = common::find(&root(&window), &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().hasPrefix(&wanted))
        })
        .expect("the button is shown");
        press(button.downcast_ref::<NSButton>().expect("a button"));
        assert_eq!(held.borrow().selected_layout, LayoutId::Column);
        assert!(named::<NSSlider>(&window, "Main pane size").isEnabled());
        window.close();
    }
}

#[cfg(target_os = "macos")]
pub use native::main as run;
