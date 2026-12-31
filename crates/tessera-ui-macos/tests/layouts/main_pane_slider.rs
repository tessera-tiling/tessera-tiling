// SPDX-License-Identifier: GPL-3.0-or-later
//! The size of the main pane on the native slider under the real pointer, the sizes it only
//! shows, and what VoiceOver reads of them.

#[cfg(target_os = "macos")]
mod native {
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSEvent, NSEventModifierFlags, NSEventType, NSSlider,
        NSWindow,
    };
    use objc2_foundation::NSPoint;
    use tessera_app_test_support::control_walk::layout_card::LayoutCard;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
    use tessera_ui::toolkit::component::{TextArg, TextRef};
    use tessera_ui::{Platform, PreferencesChange};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_test_support::assert_eq;
    use tessera_ui_test_support::conformance::{MAIN_PANE_KEPT_SIZES, main_pane_pointer_cases};

    use crate::common;
    use crate::layouts_detail_click::click;

    /// The layouts page over a session whose main pane has a size.
    struct Page {
        held: LayoutCard,
        /// How many changes the page reported.
        asked: Rc<Cell<usize>>,
        window: Retained<NSWindow>,
        _adapter: AppKitRuntimeAdapter,
    }

    impl Page {
        fn open(size: u32, mtm: MainThreadMarker) -> Self {
            let held = LayoutCard::open(Platform::MacOs);
            held.apply(&PreferencesChange::OnOutput {
                output: held
                    .model()
                    .layout_output
                    .expect("the card shows a monitor"),
                change: Box::new(PreferencesChange::SetMainPaneRatio(size)),
            });
            let asked = Rc::new(Cell::new(0));
            let (read, write, asks) = (held.clone(), held.clone(), Rc::clone(&asked));
            let (adapter, window) = common::window_over(
                Rc::new(move || read.model()),
                Rc::new(move |change| {
                    asks.set(asks.get() + 1);
                    write.apply(&change);
                    Ok(())
                }),
                SectionId::Layouts,
                mtm,
            );
            common::take_focus(&window);
            common::settle(&window);
            assert!(window.ignoresMouseEvents());
            Self {
                held,
                asked,
                window,
                _adapter: adapter,
            }
        }

        fn slider(&self) -> Retained<NSSlider> {
            let name = self.held.names().size;
            let content = self.window.contentView().expect("the window has content");
            common::find(&content, &|view| {
                view.downcast_ref::<NSSlider>().is_some_and(|slider| {
                    slider
                        .accessibilityLabel()
                        .is_some_and(|label| label.to_string() == name)
                })
            })
            .and_then(|view| view.downcast::<NSSlider>().ok())
            .expect("the slider of the main pane")
        }

        /// The session has `size`, the card shows it with its unit and VoiceOver reads it.
        fn assert_shows(&self, size: u32, asked: usize) {
            common::settle(&self.window);
            assert_eq!(self.held.model().main_pane_ratio_percent, size);
            assert_eq!(self.asked.get(), asked, "changes reported");
            let words = Localizer::with_locale("en");
            let unit = words.text(tessera_i18n::ids::UI_UNIT_PERCENT.as_str());
            let shown = format!("{size} {unit}");
            let content = self.window.contentView().expect("the window has content");
            assert!(
                common::find_text(&content, &shown).is_some(),
                "the card does not show {shown:?}"
            );
            let slider = self.slider();
            let [low, .., high] = MAIN_PANE_SIZES;
            assert_eq!(slider.integerValue(), size.clamp(low, high) as isize);
            let spoken = TextRef::new(tessera_i18n::ids::UI_LAYOUTS_MAIN_PANE_SIZE_VALUE)
                .arg("value", TextArg::Count(size.into()))
                .resolve(&words);
            let heard = slider.accessibilityValueDescription();
            assert_eq!(heard.map(|text| text.to_string()), Some(spoken));
        }
    }

    /// Takes the knob at `from` and lets it go at `to`, shares of the width of `slider`.
    fn drag(window: &NSWindow, slider: &NSSlider, from: f64, to: f64) {
        let size = slider.bounds().size;
        let event = |kind, across: f64, pressure| {
            let point = NSPoint::new(size.width * across, size.height / 2.0);
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                kind, slider.convertPoint_toView(point, None), NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 1, pressure,
            )
            .expect("a mouse event")
        };
        let app = NSApplication::sharedApplication(MainThreadMarker::from(window));
        // The slider follows the pointer in a loop of its own, which reads the queue: the last
        // event put at its start is the first one read.
        app.postEvent_atStart(&event(NSEventType::LeftMouseUp, to, 0.0), true);
        app.postEvent_atStart(&event(NSEventType::LeftMouseDragged, to, 1.0), true);
        window.sendEvent(&event(NSEventType::LeftMouseDown, from, 1.0));
        common::spin();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        for size in MAIN_PANE_KEPT_SIZES {
            println!("{size} is shown and kept");
            let page = Page::open(size, mtm);
            page.assert_shows(size, 0);
            page.window.close();
        }
        for case in main_pane_pointer_cases() {
            println!("a click on the track: {case:?}");
            let page = Page::open(case.initial, mtm);
            click(&page.window, &page.slider(), case.at, 0.5);
            page.assert_shows(case.expected, 1);
            page.window.close();

            println!("a drag of the knob: {case:?}");
            let page = Page::open(case.initial, mtm);
            let [low, .., high] = MAIN_PANE_SIZES;
            let rests = case.initial.clamp(low, high);
            let knob = f64::from(rests - low) / f64::from(high - low);
            // The middle of the knob stays half a knob inside each end of the track.
            drag(&page.window, &page.slider(), 0.05 + 0.9 * knob, case.at);
            page.assert_shows(case.expected, 1);
            page.window.close();
        }
        common::spin();
    }
}

#[cfg(target_os = "macos")]
pub use native::main as run;
