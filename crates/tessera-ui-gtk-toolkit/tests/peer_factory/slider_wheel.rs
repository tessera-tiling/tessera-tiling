// SPDX-License-Identifier: GPL-3.0-or-later
//! The wheel over a slider scrolls the page and leaves the value as it is.

use std::rc::Rc;

use crate::support::{self, settle};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_wheel_over_a_slider_scrolls_the_page_not_the_value() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.peerFactory.sliderWheel");
        let model =
            || PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let services = PreferencesServices::new(Rc::new(model), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        settle();

        let stack = support::widgets_under(window.upcast_ref())
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Stack>().ok())
            .find(|stack| stack.child_by_name("spacing").is_some())
            .expect("the section stack");
        stack.set_visible_child_name(SectionId::Spacing.id());
        settle();
        let scale = support::widgets_under(window.upcast_ref())
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Scale>().ok())
            .find(|scale| scale.is_mapped() && scale.adjustment().upper() > 0.0)
            .expect("a slider on the page");
        let pair = scale.parent().and_downcast::<gtk4::Box>();
        assert_eq!(
            pair.map(|pair| pair.spacing()),
            Some(8),
            "`.ctl {{ gap: 8px }}` parts the slider, its box and the unit"
        );
        let page = scale
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the scrolled page");
        let scroll = page.vadjustment();
        scroll.configure(0.0, 0.0, 1000.0, 10.0, 100.0, 100.0);
        let before = scale.value();

        // The scale's own wheel controller changes the value; the capture one comes first.
        let mut wheels: Vec<_> = scale
            .observe_controllers()
            .into_iter()
            .filter_map(|controller| {
                controller
                    .ok()?
                    .downcast::<gtk4::EventControllerScroll>()
                    .ok()
            })
            .collect();
        wheels.sort_by_key(|wheel| wheel.propagation_phase() != gtk4::PropagationPhase::Capture);
        for wheel in wheels {
            if wheel.emit_by_name::<bool>("scroll", &[&0.0f64, &1.0f64]) {
                break;
            }
        }

        assert_eq!(scale.value(), before, "the wheel left the value");
        assert!(scroll.value() > 0.0, "the wheel moved the page");
    });
}
