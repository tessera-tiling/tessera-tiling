// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]
//! The Window sessions page with the longest row a session can have, in both GTK looks.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_pro::preferences::window_sessions;
use tessera_pro::preferences::window_sessions_pane::{WindowSessionRow, WindowSessionsPaneModel};
use tessera_ui::extension::set_page_state;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook, show_section};
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::{
    OpenPreferences, ancestors, button_label, click_widget, find_named, find_widget, is_shown,
    settle, synced, widgets_under,
};

const NAME: &str = "Quarterly planning with the finance team";

/// Whether the reader presses or types in `widget`.
fn is_control(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::Button>() || widget.is::<gtk4::Switch>() || widget.is::<gtk4::Entry>()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_control_beside_the_longest_session_is_inside_the_window() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("every_control_beside_the_longest_session_is_inside_the_window") {
            return;
        }
        let looks: [(&str, Rc<dyn GtkLook>); 2] =
            [("gtk", Rc::new(PlainLook)), ("adwaita", adwaita_look())];
        let mut outside = Vec::new();
        let narrow = i32::try_from(WindowSpec::PREFERENCES.narrow_width()).expect("narrow width");
        for (style, look) in looks {
            for locale in ["en", "de", "ru"] {
                for width in [1120, 430, narrow] {
                    for selected in 0..5 {
                        let preview = tessera_pro_preview::for_capture_page("window-sessions");
                        let reference = preview.reference;
                        let open = OpenPreferences::builder(Rc::clone(&look))
                            .id(&format!("session-row.{style}.{locale}.w{width}"))
                            .locale(locale)
                            .sections(preview.sections)
                            .model(reference)
                            .model(|model| {
                                let state = WindowSessionsPaneModel {
                                    sessions: vec![WindowSessionRow {
                                        name: NAME.to_owned(),
                                        entries: 12,
                                        saved_at: "12/12 09:14".to_owned(),
                                    }],
                                    shortcuts: [(
                                        NAME.to_owned(),
                                        "<Super><Control><Alt><Shift>F12".to_owned(),
                                    )]
                                    .into(),
                                    refused: vec![NAME.to_owned()],
                                    ..WindowSessionsPaneModel::default()
                                };
                                set_page_state(model, window_sessions::SECTION, &state);
                            })
                            .size(width, 900)
                            .open();
                        assert!(show_section(&open.window, window_sessions::SECTION));
                        settle();
                        let localizer = tessera_i18n::Localizer::with_locale(locale);
                        let messages = [
                            tessera_pro::i18n::ids::UI_WORKING_OPEN,
                            tessera_pro::i18n::ids::UI_WORKING_CHANGE,
                            tessera_pro::i18n::ids::UI_WORKING_REMOVE,
                            tessera_i18n::ids::UI_WINDOW_SESSIONS_RENAME,
                            tessera_i18n::ids::UI_WINDOW_SESSIONS_DELETE,
                        ];
                        let buttons: Vec<gtk4::Button> = messages
                            .into_iter()
                            .map(|message| {
                                let label = localizer.text(message.as_str());
                                widgets_under(open.window.upcast_ref())
                                    .into_iter()
                                    .find_map(|widget| {
                                        widget.downcast::<gtk4::Button>().ok().filter(|button| {
                                            is_shown(button.upcast_ref())
                                                && button_label(button).as_deref()
                                                    == Some(label.as_str())
                                        })
                                    })
                                    .unwrap_or_else(|| {
                                        panic!("{style} {locale} {width}: missing {label}")
                                    })
                            })
                            .collect();
                        let button = &buttons[selected];
                        if let Some(scroller) = button
                            .ancestor(gtk4::ScrolledWindow::static_type())
                            .and_downcast::<gtk4::ScrolledWindow>()
                        {
                            let rect = button
                                .compute_bounds(&scroller)
                                .expect("button in scroller");
                            let adjustment = scroller.vadjustment();
                            adjustment.set_value(
                                adjustment.value() + f64::from(rect.y())
                                    - f64::from(scroller.height()) / 2.0,
                            );
                            settle();
                        }
                        let bounds = button
                            .compute_bounds(&open.window)
                            .expect("button in window");
                        let ancestry: Vec<_> = ancestors(button.upcast_ref())
                            .filter_map(|ancestor| {
                                ancestor.compute_bounds(&open.window).map(|bounds| {
                                    let scroll =
                                        ancestor.downcast_ref::<gtk4::ScrolledWindow>().map(|s| {
                                            let adjustment = s.vadjustment();
                                            (adjustment.value(), adjustment.page_size())
                                        });
                                    (
                                        ancestor.type_().name().to_string(),
                                        ancestor.overflow(),
                                        bounds,
                                        scroll,
                                        ancestor.is::<gtk4::Viewport>(),
                                    )
                                })
                            })
                            .collect();
                        for (name, overflow, clip, _, viewport) in &ancestry {
                            if *overflow != gtk4::Overflow::Hidden && !viewport {
                                continue;
                            }
                            assert!(
                                bounds.x() >= clip.x()
                                    && bounds.y() >= clip.y()
                                    && bounds.x() + bounds.width() <= clip.x() + clip.width()
                                    && bounds.y() + bounds.height() <= clip.y() + clip.height(),
                                "{style} {locale} {width}: {:?} allocation {:?} bounds {bounds:?}, clipped by {name}: {ancestry:?}",
                                button_label(button),
                                button.allocation()
                            );
                        }
                        assert!(
                            bounds.x() >= 0.0
                                && bounds.y() >= 0.0
                                && bounds.x() + bounds.width() <= open.window.width() as f32
                                && bounds.y() + bounds.height() <= open.window.height() as f32
                        );
                        let pressed = Rc::new(Cell::new(false));
                        let observed = Rc::clone(&pressed);
                        button.connect_clicked(move |_| observed.set(true));
                        click_widget(&open.window, button);
                        assert!(
                            pressed.get(),
                            "{style} {locale} {width}: press did not reach the button"
                        );
                        let room = f64::from(width);
                        for control in widgets_under(open.window.upcast_ref()) {
                            if !is_control(&control) || !is_shown(&control) {
                                continue;
                            }
                            let place = control.compute_bounds(&open.window).expect("a place");
                            let end = f64::from(place.x() + place.width());
                            if f64::from(place.x()) < 0.0 || end > room {
                                outside.push(format!(
                                    "{style} {locale} {width}: {:?} ends at {end}",
                                    control.widget_name()
                                ));
                            }
                        }
                    }
                }
            }
        }
        assert!(outside.is_empty(), "{}", outside.join("\n"));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn slider_row_wraps_below_its_title_in_a_narrow_wide_window() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("slider_row_wraps_below_its_title_in_a_narrow_wide_window") {
            return;
        }
        let looks: [(&str, Rc<dyn GtkLook>); 2] =
            [("gtk", Rc::new(PlainLook)), ("adwaita", adwaita_look())];
        for (style, look) in looks {
            let open = OpenPreferences::builder(look)
                .id(&format!("slider-wrap.{style}"))
                .model(|model| {
                    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
                })
                .size(700, 900)
                .open();
            assert!(show_section(
                &open.window,
                tessera_ui::preferences::navigation::SectionId::Application
            ));
            settle();
            let root = open.window.upcast_ref::<gtk4::Widget>();
            let slider =
                find_named(root, "application.hud-duration-slider").expect("duration slider");
            let title = find_widget(root, &|widget| {
                widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == "Display duration")
            })
            .expect("duration title");
            let slider = slider
                .compute_bounds(&open.window)
                .expect("slider position");
            let title = title.compute_bounds(&open.window).expect("title position");
            assert!(
                slider.y() >= title.y() + title.height(),
                "{style}: slider must wrap below its title at 700 px"
            );
        }
    });
}
