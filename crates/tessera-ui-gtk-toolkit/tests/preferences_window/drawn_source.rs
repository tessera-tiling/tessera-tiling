// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::cell::RefCell;

use gtk4::prelude::*;
use support::{find_widget, settle};
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

/// The width of every drawing area of `window`: a drawn diagram is as wide as the grid of the
/// drawn values.
fn drawing_widths(window: &gtk4::ApplicationWindow) -> Vec<i32> {
    let widths = RefCell::new(Vec::new());
    // `find_widget` stops at the first hit, so the predicate collects and never matches.
    let _ = find_widget(window.upcast_ref(), &|widget| {
        if let Some(area) = widget.downcast_ref::<gtk4::DrawingArea>() {
            widths.borrow_mut().push(area.content_width());
        }
        false
    });
    widths.into_inner()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_draws_the_diagram_the_model_carries() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.drawnSource");
        let mut model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let default = DrawnValues::DEFAULT.diagram.width;
        let carried = default + 40;
        model.drawn.diagram.width = carried;

        let services = PreferencesServices::new(
            std::rc::Rc::new(move || model.clone()),
            std::rc::Rc::new(|_| Ok(())),
        );
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        settle();
        // The window builds a page when it is shown: every page is shown once.
        for section in tessera_ui::SectionId::all().iter().copied() {
            tessera_ui_gtk_toolkit::preferences::show_section(&window, section);
            settle();
        }

        let widths = drawing_widths(&window);
        assert!(
            widths.contains(&i32::from(carried)),
            "no diagram is {carried} wide, the width the model carries: {widths:?}"
        );
        assert!(
            !widths.contains(&i32::from(default)),
            "a diagram kept the default width {default}: {widths:?}"
        );
    });
}
