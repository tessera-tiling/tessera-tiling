// SPDX-License-Identifier: GPL-3.0-or-later
//! The native controls of the layout card, used one by one: each sends its change to the
//! session, and the card shows the value the session then has.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use tessera_app_test_support::control_walk::layout_card::LayoutCard;

    use objc2::rc::Retained;
    use objc2::{DowncastTarget, MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSButton, NSControl, NSControlStateValueOn, NSPopUpButton, NSSlider,
        NSStepper, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::{NSString, ns_string};
    use tessera_core::layout::LayoutId;
    use tessera_ui::Platform;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::layouts::RATIO_PRESETS;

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

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let held = LayoutCard::open(Platform::MacOs);
        let names = held.names();
        let read = held.clone();
        let write = held.clone();
        let (_adapter, window) = common::window_over(
            Rc::new(move || {
                let mut model = read.model();
                let mac = common::mac_model(&tessera_i18n::Localizer::with_locale("en"));
                model.drawn = mac.drawn;
                model.general.terms.modifier_names = mac.general.terms.modifier_names;
                model
            }),
            Rc::new(move |change| {
                write.apply(&change);
                Ok(())
            }),
            SectionId::Layouts,
            mtm,
        );
        common::settle(&window);

        for percent in RATIO_PRESETS {
            let title = format!("{percent}%");
            press(&common::chip(&root(&window), &title).expect("the preset is shown"));
            assert_eq!(held.model().main_pane_ratio_percent, percent);
            let slider: Retained<NSSlider> = named(&window, &names.size);
            assert_eq!(slider.integerValue(), percent as isize);
            let chip = common::chip(&root(&window), &title).expect("the preset is shown");
            assert_eq!(chip.state(), NSControlStateValueOn, "{title}");
        }

        let slider: Retained<NSSlider> = named(&window, &names.size);
        slider.setIntegerValue(40);
        send(&slider);
        assert_eq!(held.model().main_pane_ratio_percent, 40);
        assert_eq!(named::<NSSlider>(&window, &names.size).integerValue(), 40);

        step_up(&window, &names.count);
        assert_eq!(held.model().main_pane_count, 2);
        assert_eq!(field(&window, &names.count), "2");

        let before = held.saved();
        let sample: u32 = field(&window, &names.sample).parse().expect("a number");
        step_up(&window, &names.sample);
        assert_eq!(field(&window, &names.sample), (sample + 1).to_string());

        assert_eq!(held.saved(), before);
        let step: Retained<NSTextField> = named(&window, &names.step);
        step.setStringValue(ns_string!("12"));
        send(&step);
        assert!((held.model().layouts.window_resize_step - 12.0).abs() < 1e-9);
        assert_eq!(field(&window, &names.step), "12");

        let menu = named::<NSPopUpButton>(&window, &names.move_layout);
        menu.selectItemWithTitle(ns_string!("Move to start"));
        assert_eq!(menu.indexOfSelectedItem(), 1);
        send(&menu);
        assert_eq!(
            held.model().layouts.active_cycle,
            [LayoutId::Tall, LayoutId::Wide, LayoutId::Column]
        );
        let moved = named::<NSPopUpButton>(&window, &names.move_layout);
        assert_eq!(moved.indexOfItemWithTitle(ns_string!("Move to start")), -1);
        assert!(moved.indexOfItemWithTitle(ns_string!("Move later")) >= 0);

        press(&common::titled(&root(&window), "Remove").expect("the button is shown"));
        assert_eq!(
            held.model().layouts.active_cycle,
            [LayoutId::Wide, LayoutId::Column]
        );

        // The next card is not in use: its main pane is not offered until it is.
        assert!(!named::<NSSlider>(&window, &names.size).isEnabled());
        let wanted = NSString::from_str(&names.use_layout);
        let button = common::find(&root(&window), &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().hasPrefix(&wanted))
        })
        .expect("the button is shown");
        press(button.downcast_ref::<NSButton>().expect("a button"));
        assert_eq!(held.model().selected_layout, LayoutId::Wide);
        assert!(named::<NSSlider>(&window, &names.size).isEnabled());
        window.close();
    }
}

#[cfg(target_os = "macos")]
pub use native::main as run;
