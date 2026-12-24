// SPDX-License-Identifier: GPL-3.0-or-later
//! The numbers of the layout card under the real pointer and the real keyboard: a click on an
//! arrow or on the slider reaches that control and not the card around it, and a typed number
//! counts after Return and after the box loses the focus.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use tessera_app_test_support::control_walk::layout_card::LayoutCard;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{NSSlider, NSStepper, NSTextField};
    use tessera_ui::Platform;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui_test_support::assert_eq;

    use crate::common;
    use crate::input::{click, named, press_return, type_in};

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let held = LayoutCard::open(Platform::MacOs);
        let names = held.names();
        let (read, write) = (held.clone(), held.clone());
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
        window.setIgnoresMouseEvents(false);

        let field = || named::<NSTextField>(&window, &names.count).expect("the box");
        let count = |what: &str, wanted: u32| {
            assert_eq!(held.model().main_pane_count, wanted, "{what}");
            let shown = field().stringValue();
            assert_eq!(shown.to_string(), wanted.to_string(), "{what}");
        };
        let arrow = |up: f64| {
            let arrows: Retained<NSStepper> = named(&window, &names.count).expect("the arrows");
            click(&window, &arrows, 0.5, up);
        };
        arrow(0.75);
        count("the upper arrow", 2);
        arrow(0.75);
        count("the upper arrow again", 3);
        arrow(0.25);
        count("the lower arrow", 2);

        type_in(&window, &field(), "1");
        press_return(&window);
        count("typed, then Return", 1);
        type_in(&window, &field(), "2");
        window.makeFirstResponder(None);
        common::spin();
        count("typed, then the box left", 2);

        let slider: Retained<NSSlider> = named(&window, &names.size).expect("the slider");
        let before = held.model().main_pane_ratio_percent;
        click(&window, &slider, 0.9, 0.5);
        assert!(
            held.model().main_pane_ratio_percent > before,
            "the slider stays at {before}"
        );
        window.close();
    }
}

#[cfg(target_os = "macos")]
pub use native::main as run;
